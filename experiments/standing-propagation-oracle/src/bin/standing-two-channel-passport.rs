use ratahq_standing_propagation_oracle::two_channel_passport::run_two_channel_passport;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let envelope = run_two_channel_passport()?;
    println!("{}", serde_json::to_string_pretty(&envelope)?);
    Ok(())
}
