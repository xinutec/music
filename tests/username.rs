//! What may be linked as a Last.fm username, checked before it reaches a query.

use music::routes::api::valid_username;

#[test]
fn last_fm_usernames_are_accepted() {
    for ok in ["someone", "RJ", "some_one-2", "abcdefghijklmno"] {
        assert!(valid_username(ok), "{ok}");
    }
}

#[test]
fn anything_else_is_refused() {
    for bad in [
        "",
        "a",
        "2fast",
        "with space",
        "a&b=c",
        "abcdefghijklmnop",
        "ünï",
    ] {
        assert!(!valid_username(bad), "{bad:?}");
    }
}
