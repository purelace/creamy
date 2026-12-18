pub trait KeyName<I> {
    type Output;
    type Value;
    fn wrap(value: Self::Value) -> I;
    unsafe fn extract(input: I) -> Self::Output;
    unsafe fn extract_ref(input: &I) -> &Self::Output;
    unsafe fn extract_mut(input: &mut I) -> &mut Self::Output;
}
