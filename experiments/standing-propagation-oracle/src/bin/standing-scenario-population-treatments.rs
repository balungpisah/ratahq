use std::process::ExitCode;

use ratahq_standing_propagation_oracle::scenario_population_treatments::run_scenario_population_treatments;

fn main() -> ExitCode {
    match run_scenario_population_treatments().and_then(|report| {
        serde_json::to_writer_pretty(std::io::stdout(), &report)?;
        println!();
        Ok(())
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing scenario population treatments refused: {error}");
            ExitCode::FAILURE
        }
    }
}
