//! The session owns cache entries. Reachable function owners make their entries GC roots.
use super::*;
use std::{collections::VecDeque, sync::Weak};

#[derive(Clone, Debug)]
pub(crate) struct MemoConfig {
    timeout: Option<i128>,
    maximum: Option<usize>,
}
impl MemoConfig {
    pub(super) fn parse(value: Option<&Value>) -> Result<Self, &'static str> {
        let mut seconds = 3600i32;
        let mut maximum = -1i32;
        let mut expiry_seen = false;
        let mut maximum_seen = false;
        let values: Vec<&Value> = match value {
            Some(Value::Set(values)) => values.iter().collect(),
            Some(v) => vec![v],
            None => vec![],
        };
        let integer = |v: &Value| match v {
            Value::Integer(n) => Some(
                (n.big().as_ref() & BigInt::from(u32::MAX))
                    .to_u32()
                    .unwrap() as i32,
            ),
            _ => None,
        };
        for value in values {
            let Value::Data {
                constructor,
                fields,
                keywords,
                ..
            } = value
            else {
                continue;
            };
            if constructor == "expireAfter" {
                if expiry_seen {
                    return Err("Multiple expiration configurations are not supported.");
                }
                expiry_seen = true;
                for (name, multiplier) in [("seconds", 1i32), ("minutes", 60), ("hours", 3600)] {
                    if let Some(n) = keywords.get(name).and_then(integer) {
                        seconds = n.wrapping_mul(multiplier);
                        break;
                    }
                }
            } else if constructor == "maximumSize" {
                if maximum_seen {
                    return Err("Multiple size configurations are not supported.");
                }
                maximum_seen = true;
                if let Some(n) = fields.first().and_then(integer) {
                    maximum = n;
                }
            }
        }
        Ok(Self {
            timeout: (seconds > 0).then_some(i128::from(seconds)),
            maximum: (maximum > 0).then_some(maximum as usize),
        })
    }
}

#[derive(Debug)]
struct Entry {
    /// Equal arguments have equal hashes. A cache can hold thousands of entries.
    hash: u64,
    arguments: Vec<Value>,
    keywords: crate::VecMap<Value>,
    result: TypedValue,
    accessed: i128,
}
#[derive(Debug)]
struct Cache {
    _owner: Weak<Function>,
    config: MemoConfig,
    entries: VecDeque<Entry>,
}
#[derive(Debug, Default)]
pub(crate) struct MemoStore {
    caches: BTreeMap<usize, Cache>,
}
fn arguments_hash(arguments: &[TypedValue]) -> u64 {
    arguments.iter().fold(0, |hash, argument| {
        hash.wrapping_mul(31)
            .wrapping_add(crate::entries::hash_of(&argument.value))
    })
}
impl MemoStore {
    pub(crate) fn identity(owner: &Arc<Function>) -> usize {
        Arc::as_ptr(owner) as usize
    }
    pub(super) fn now() -> Result<i128, (&'static str, String)> {
        crate::benchmark::Benchmark::NanoTime
            .execute()
            .map(|n| n / 1_000_000_000)
    }
    pub(super) fn lookup(
        &mut self,
        owner: &Arc<Function>,
        arguments: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
        now: i128,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Option<TypedValue>, &'static str> {
        let Some(cache) = self.caches.get_mut(&Self::identity(owner)) else {
            return Ok(None);
        };
        cache.expire(now);
        if cache.entries.is_empty() {
            return Ok(None);
        }
        let hash = arguments_hash(arguments);
        let mut found = None;
        for (index, entry) in cache.entries.iter().enumerate() {
            if interrupt() {
                return Err("Interrupted");
            }
            if entry.hash != hash
                || entry.arguments.len() != arguments.len()
                || entry.keywords.len() != keywords.len()
            {
                continue;
            }
            let mut same = true;
            for (stored, actual) in entry.arguments.iter().zip(arguments) {
                if !stored.equal(&actual.value)? {
                    same = false;
                    break;
                }
            }
            if same {
                for (name, stored) in &entry.keywords {
                    if !keywords
                        .get(name)
                        .map(|v| stored.equal(&v.value))
                        .transpose()?
                        .unwrap_or(false)
                    {
                        same = false;
                        break;
                    }
                }
            }
            if same {
                found = Some(index);
                break;
            }
        }
        let Some(index) = found else { return Ok(None) };
        let mut entry = cache.entries.remove(index).unwrap();
        entry.accessed = now;
        let result = entry.result.clone();
        cache.entries.push_back(entry);
        Ok(Some(result))
    }
    pub(super) fn store(
        &mut self,
        owner: &Arc<Function>,
        arguments: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
        result: TypedValue,
        now: i128,
    ) {
        let cache = self
            .caches
            .entry(Self::identity(owner))
            .or_insert_with(|| Cache {
                _owner: Arc::downgrade(owner),
                config: owner
                    .memo
                    .clone()
                    .expect("Memo owners have a configuration."),
                entries: VecDeque::new(),
            });
        cache.expire(now);
        if let Some(maximum) = cache.config.maximum {
            while cache.entries.len() >= maximum {
                cache.entries.pop_front();
            }
        }
        cache.entries.push_back(Entry {
            hash: arguments_hash(arguments),
            arguments: arguments.iter().map(|v| v.value.clone()).collect(),
            keywords: keywords
                .iter()
                .map(|(k, v)| (k.clone(), v.value.clone()))
                .collect(),
            result,
            accessed: now,
        });
    }
    pub(crate) fn expire(&mut self) {
        if self.caches.is_empty() {
            return;
        }
        if let Ok(now) = Self::now() {
            for cache in self.caches.values_mut() {
                cache.expire(now);
            }
        }
    }
    pub(crate) fn roots(&self, owner: &Arc<Function>) -> Vec<&Value> {
        let mut values = Vec::new();
        if let Some(cache) = self.caches.get(&Self::identity(owner)) {
            for entry in &cache.entries {
                values.extend(&entry.arguments);
                values.extend(entry.keywords.values());
                values.push(&entry.result.value);
            }
        }
        values
    }
    pub(crate) fn retain(&mut self, owners: &BTreeSet<usize>) {
        self.caches.retain(|id, _| owners.contains(id));
    }
}
impl Cache {
    fn expire(&mut self, now: i128) {
        if let Some(timeout) = self.config.timeout {
            self.entries
                .retain(|entry| now.saturating_sub(entry.accessed) < timeout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn owner(configuration: &str) -> (Session, Arc<Function>) {
        let mut session = Session::new();
        let source = "workspace:///MemoUnit.rsc";
        let code =
            format!("module MemoUnit import util::Memo; @memo{configuration} int f(int x)=x;");
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///memo-unit",
                "1;",
                source,
                &[ModuleSource {
                    source: source.into(),
                    code,
                }],
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        let scope = session.scopes.find(0, "f").unwrap();
        let Value::Function(functions) = &session.scopes.get(scope).bindings["f"].value else {
            panic!()
        };
        let function = functions[0].function.clone();
        (session, function)
    }
    #[test]
    fn configuration_units_and_disabled_limits() {
        for (configuration, seconds, maximum) in [
            ("", Some(3600), None),
            ("=expireAfter(seconds=2)", Some(2), None),
            ("=expireAfter(minutes=3)", Some(180), None),
            ("=expireAfter(hours=4)", Some(14400), None),
            ("={expireAfter(seconds=0),maximumSize(0)}", None, None),
            (
                "={expireAfter(minutes=5),maximumSize(500)}",
                Some(300),
                Some(500),
            ),
        ] {
            let (_, owner) = owner(configuration);
            assert_eq!(
                owner.memo.as_ref().unwrap().timeout,
                seconds,
                "{configuration}"
            );
            assert_eq!(
                owner.memo.as_ref().unwrap().maximum,
                maximum,
                "{configuration}"
            );
        }
    }
    #[test]
    fn expiration_refreshes_on_access() {
        let (mut session, owner) = owner("=expireAfter(seconds=3)");
        let args = [TypedValue::plain(Value::Integer(1.into()))];
        let kws = BTreeMap::new();
        let store = &mut session.scopes.memo;
        store.store(&owner, &args, &kws, args[0].clone(), 10);
        assert!(store
            .lookup(&owner, &args, &kws, 12, &|| false)
            .unwrap()
            .is_some());
        assert!(store
            .lookup(&owner, &args, &kws, 14, &|| false)
            .unwrap()
            .is_some());
        assert!(store
            .lookup(&owner, &args, &kws, 17, &|| false)
            .unwrap()
            .is_none());
    }
    #[test]
    fn configured_capacity_evicts_entries() {
        let (mut session, owner) = owner("=maximumSize(1)");
        let a = [TypedValue::plain(Value::Integer(1.into()))];
        let b = [TypedValue::plain(Value::Integer(2.into()))];
        let kws = BTreeMap::new();
        let store = &mut session.scopes.memo;
        store.store(&owner, &a, &kws, a[0].clone(), 0);
        store.store(&owner, &b, &kws, b[0].clone(), 0);
        assert_eq!(store.caches[&MemoStore::identity(&owner)].entries.len(), 1);
        assert!(store
            .lookup(&owner, &a, &kws, 0, &|| false)
            .unwrap()
            .is_none());
        assert!(store
            .lookup(&owner, &b, &kws, 0, &|| false)
            .unwrap()
            .is_some());
    }
    #[test]
    fn unreachable_self_keys_do_not_keep_their_owner_alive() {
        let mut session = Session::new();
        let source = "workspace:///Cycle.rsc";
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///memo-cycle",
                "keep(keep);",
                source,
                &[ModuleSource {
                    source: source.into(),
                    code: "module Cycle @memo value keep(value x)=x;".into(),
                }],
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(session.scopes.memo.caches.len(), 1);
        let owner = session
            .scopes
            .memo
            .caches
            .values()
            .next()
            .unwrap()
            ._owner
            .clone();
        let next = "workspace:///Empty.rsc";
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///memo-remove",
                "1;",
                next,
                &[ModuleSource {
                    source: next.into(),
                    code: "module Empty".into(),
                }],
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(session.scopes.memo.caches.len(), 0);
        assert!(owner.upgrade().is_none());
    }
    #[test]
    fn cached_argument_closures_keep_their_scope_alive() {
        let mut session = Session::new();
        let source = "workspace:///ArgumentRoot.rsc";
        let code = "module ArgumentRoot @memo int apply(int(int) f)=f(2); int run(){int n=5;int inner(int x)=x+n;return apply(inner);}";
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///memo-argument",
                "run();",
                source,
                &[ModuleSource {
                    source: source.into(),
                    code: code.into(),
                }],
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some("7"));
        let cache = session.scopes.memo.caches.values().next().unwrap();
        let Value::Function(functions) = &cache.entries[0].arguments[0] else {
            panic!()
        };
        let environment = functions[0].environment;
        assert_eq!(
            session.scopes.get(environment).bindings["n"]
                .value
                .display(),
            "5"
        );
    }
}
