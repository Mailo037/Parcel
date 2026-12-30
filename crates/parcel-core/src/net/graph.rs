use super::smtp::{Parting, Refusal};
pub async fn hand_over(_token: &str, _raw: &[u8]) -> Result<Parting, Refusal> {
    unimplemented!()
}
