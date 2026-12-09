use rand::Rng;
use sha2::{Digest, Sha512};

use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

/// Build a signed Codeforces API URL.
///
/// The signature is an unkeyed `SHA512(rand + "/" + method + "?" + sorted_params + "#" + secret)`,
/// where `sorted_params` includes `apiKey` and `time`. Gyms require this; regular
/// contests reject authenticated requests and only accept anonymous bare `contestId`.
pub fn signed_url(method: &str, params: &[(&str, String)]) -> Result<String, String> {
  let api_key = env::var("CODEFORCES_API_KEY").map_err(|_| missing("CODEFORCES_API_KEY"))?;
  let secret = env::var("CODEFORCES_API_SECRET").map_err(|_| missing("CODEFORCES_API_SECRET"))?;

  let time = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_err(|_| "System clock is before UNIX epoch".to_owned())?
    .as_secs()
    .to_string();

  let mut all: Vec<(String, String)> = params
    .iter()
    .map(|(k, v)| (k.to_string(), v.clone()))
    .collect();
  all.push(("apiKey".to_owned(), api_key));
  all.push(("time".to_owned(), time));
  all.sort();

  let query = all
    .iter()
    .map(|(k, v)| format!("{k}={v}"))
    .collect::<Vec<_>>()
    .join("&");

  let rand_prefix: String = rand::thread_rng()
    .sample_iter(&rand::distributions::Alphanumeric)
    .take(6)
    .map(char::from)
    .collect();

  let mut hasher = Sha512::new();
  hasher.update(format!("{rand_prefix}/{method}?{query}#{secret}").as_bytes());
  let sig = hasher
    .finalize()
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect::<String>();

  Ok(format!(
    "https://codeforces.com/api/{method}?{query}&apiSig={rand_prefix}{sig}"
  ))
}

fn missing(name: &str) -> String {
  format!("{name} is not set, cannot talk to the Codeforces API")
}

#[cfg(test)]
mod tests {
  use super::*;

  // Codeforces expects an UNKEYED SHA512 of "rand/method?query#secret".
  // Vector generated independently with hashlib.sha512.
  #[test]
  fn signature_is_plain_sha512_of_secret_appended_string() {
    let expected = "274594b4d71f109f102cb0ee0de897eab426f6760b3ae691151d3ff9965194769b66f5e91749ddf681ac40fbc225e95f2763e6b2dd325f085ec6ae7fdd618704";
    let query = "apiKey=4954acfa60df5a1b87f66108f0e6e3efaf7f7893&contestId=104017&showUnofficial=true&time=1796838079";
    let secret = "cbf2e7d606b8cd1fc7e1e382b7fa0be2e256d01e";
    let mut hasher = Sha512::new();
    hasher.update(format!("NUM1Iq/contest.standings?{query}#{secret}").as_bytes());
    let sig = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();
    assert_eq!(sig, expected);
  }

  #[test]
  fn signed_url_shape() {
    std::env::set_var("CODEFORCES_API_KEY", "key");
    std::env::set_var("CODEFORCES_API_SECRET", "secret");
    let url = signed_url("contest.standings", &[("contestId", "1".to_owned())]).unwrap();
    assert!(url.starts_with("https://codeforces.com/api/contest.standings?apiKey=key&contestId=1&time="));
    let sig = url.split("&apiSig=").nth(1).unwrap();
    assert_eq!(sig.len(), 6 + 128);
    assert!(sig[6..].chars().all(|c| c.is_ascii_hexdigit()));
  }
}
