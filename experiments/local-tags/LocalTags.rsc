module LocalTags
import util::Memo;

int documented(int n) {
    @doc{
    Return the next value. This tag can contain {nested braces}.
    }
    @synopsis{A helper.}
    int next() { return n + 1; }
    return next();
}

int memoized() {
    int calls = 0;
    @doc{Count the calls that miss the cache.}
    @memo={maximumSize(10)}
    int local(int x) {
        calls += 1;
        return x + 1;
    }
    int first = local(2);
    int second = local(2);
    return first + second + calls;
}

int dispatched() {
    @doc{A literal special case.}
    int local(0) = 10;
    @doc{The fallback.}
    default int local(int x) = x;
    return local(0) + local(2);
}

int localVisibility(int n) {
    private int inner() = n;
    @doc{A local function with explicit visibility.}
    public int helper() = inner() + 1;
    return helper();
}
