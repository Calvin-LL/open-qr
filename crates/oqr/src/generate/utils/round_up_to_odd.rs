pub trait RoundUpToOdd {
    fn round_up_to_odd(&self) -> Self;
}
impl RoundUpToOdd for f32 {
    fn round_up_to_odd(&self) -> Self {
        let ceil = self.ceil();
        if ceil % 2.0 == 0.0 { ceil + 1.0 } else { ceil }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_up_to_odd() {
        assert_eq!(31.0.round_up_to_odd(), 31.0);
        assert_eq!(31.1.round_up_to_odd(), 33.0);
        assert_eq!(30.9.round_up_to_odd(), 31.0);
        assert_eq!(31.0.round_up_to_odd(), 31.0);
    }
}
