use std::process::ExitCode;

use ratahq_standing_propagation_oracle::social_parameter_selection::run_social_parameter_selection;

fn main() -> ExitCode {
    match run_social_parameter_selection().and_then(|report| {
        serde_json::to_writer_pretty(std::io::stdout(), &report)?;
        println!();
        Ok(())
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing social parameter selection refused: {error}");
            ExitCode::FAILURE
        }
    }
}
