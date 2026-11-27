module WhileGuards

bool guardsRestart() {
    int total = 0;
    list[int] xs = [1,2,3];
    while ([int head, *int tail] := xs, head < 3) {
        total += head;
        xs = tail;
    }
    return total == 3 && xs == [3];
}

bool layoutPattern() {
    list[int] xs = [0,1,2,3];
    while ([*int pre, int a, int b, *int post] := xs, a == 1, b == 2) {
        xs = [*pre, *post];
    }
    return xs == [0,3];
}

bool firstSatisfyingBinding() {
    list[int] seen = [];
    while (x <- [1,2,3], x > 1, seen == []) {
        seen += x;
    }
    return seen == [2];
}

bool retryAfterFail() {
    list[int] seen = [];
    loop: while (seen == [], x <- [1,2,3], x > 0) {
        seen += x;
        if (x == 1) fail loop;
        break loop;
    }
    return seen == [1,2];
}

bool continueRestarts() {
    int i = 0;
    list[int] seen = [];
    loop: while (i < 2, x <- [1,2]) {
        i += 1;
        seen += x;
        continue loop;
    }
    return seen == [1,1];
}

bool shortCircuit() {
    while (false, 1 / 0 == 0) { return false; }
    return true;
}

bool accumulation() {
    int n = 0;
    list[int] values;
    values = while (n < 3, int x := n) {
        n += 1;
        append x;
    }
    return values == [0,1,2];
}

int escapesWithReturn() {
    while (x <- [1,2,3], x > 1) { return x; }
    return -1;
}

int nonBoolean() {
    while (true, 1) { return 0; }
    return -1;
}
