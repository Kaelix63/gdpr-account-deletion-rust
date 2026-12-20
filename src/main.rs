use gdpr_account_deletion::{onboarding_request, temporary_key_requests};

fn main() {
    let _api_key = std::env::var("INFRAI_API_KEY").expect("set INFRAI_API_KEY");
    let recipient = std::env::args().nth(1)
        .or_else(|| std::env::var("ONBOARDING_EMAIL").ok())
        .expect("provide an onboarding email as the first argument or ONBOARDING_EMAIL");
    let onboarding = onboarding_request(&recipient, "tenant-acme-onboard-1");
    let rotation = temporary_key_requests();
    println!("{} {}", onboarding.method, onboarding.path);
    println!("{} {}", rotation[0].method, rotation[0].path);
    println!("{} {}", rotation[1].method, rotation[1].path);
    println!("{} {}", rotation[2].method, rotation[2].path);
    println!("account-delete: revoke every listed session, then revoke the account key");
}
