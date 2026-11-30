//! Issue #244: the executor has no `SQRT` function. BBC BASIC has no `SQRT`:
//! the square root function is `SQR`. A program can use `SQRT` as an array.

use crate::common::run_with_limit;

#[test]
fn sqr_of_16_gives_4() {
    let (result, output) = run_with_limit(&["10 PRINT SQR(16)"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "4");
}

#[test]
fn an_array_named_sqrt_works() {
    let (result, output) =
        run_with_limit(&["10 DIM SQRT(2)", "20 SQRT(1) = 5", "30 PRINT SQRT(1)"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "5");
}
