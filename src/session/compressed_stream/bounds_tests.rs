use super::*;
use crate::session::files::Files;
use std::cell::Cell;

#[test]
fn decoding_accepts_the_resource_limit_and_rejects_one_byte_more() {
    let wrapper = SourceLocationValue::parse("compressed+memory:///limit.gz").unwrap();
    let gzip = |length| {
        let mut writer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        writer.write_all(&vec![0; length]).unwrap();
        writer.finish().unwrap()
    };
    let allowed = decode(&wrapper, &gzip(MAX_RESOURCE_BYTES), &|| false).unwrap();
    assert_eq!(allowed.len(), MAX_RESOURCE_BYTES);
    assert!(allowed.iter().all(|byte| *byte == 0));
    assert!(matches!(
        decode(&wrapper, &gzip(MAX_RESOURCE_BYTES + 1), &|| false),
        Err(ResourceError::Limit(_))
    ));
    assert!(matches!(
        encode(&wrapper, &vec![0; MAX_RESOURCE_BYTES + 1], &|| false),
        Err(ResourceError::Limit(_))
    ));
}

#[test]
fn interrupted_writes_keep_the_original_encoded_file() {
    let mut files = Files::default();
    for extension in ["gz", "zst"] {
        let wrapper =
            SourceLocationValue::parse(&format!("compressed+memory:///interrupt.{extension}"))
                .unwrap();
        let raw = backing_location(&wrapper).unwrap();
        files.write(&wrapper, b"old".to_vec(), &|| false).unwrap();
        let original = files.read(&raw, &|| false).unwrap();

        let polls = Cell::new(0);
        let interrupted = || {
            polls.set(polls.get() + 1);
            // Request interruption once, after encoding starts.
            polls.get() == 3
        };
        assert_eq!(
            files.write(&wrapper, vec![b'x'; 32 * 1024], &interrupted),
            Err(ResourceError::Interrupted),
        );
        assert_eq!(files.read(&raw, &|| false).unwrap(), original);
        assert_eq!(files.read(&wrapper, &|| false).unwrap(), b"old");
    }
}
