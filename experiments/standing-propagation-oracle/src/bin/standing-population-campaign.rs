use std::process::ExitCode;

use ratahq_standing_propagation_oracle::population_campaign::run_population_campaign;

fn main() -> ExitCode {
    match run_population_campaign().and_then(|report| {
        serde_json::to_writer_pretty(std::io::stdout(), &report)?;
        println!();
        Ok(())
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing population campaign refused: {error}");
            ExitCode::FAILURE
        }
    }
}
