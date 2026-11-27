module CheckerComments

int branch(bool first) {
    int result = 0;
    if (first) {
        result = 1;
    } else {
        result = 2;
    }
    // result = 3;
    // if (result != 3) {
    //     println("comment");
    //     result = 4;
    // }
    return result;
}

@memo
int configured(int n) {
    // println("comment");
    return n + 1;
}

int next(int n) {
    // println("comment");
    return configured(n) + 1;
}

bool check() = branch(true) == 1 && branch(false) == 2 && next(5) == 7
    && 12 / /* keep division */ 3 == 4
    && /^a$/ := "a";
