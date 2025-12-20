use std::process::exit;

use status::handlers::{handle_journey, handlearrival, handlecrowding, handledisruption};
#[tokio::main]
async fn main() {
    println!("1 - Journey planner\n2 - Arrivals\n3 - Disruption\n4 - Crowding");
    let mut input = String::new();
    let _ = std::io::stdin().read_line(&mut input);

    let input = input.trim().parse::<u32>();
    let input = match input {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            exit(1)
        }
    };
    match input {
        1 => handle_journey().await,
        2 => handlearrival().await,
        3 => handledisruption().await,
        4 => handlecrowding().await,
        _ => {
            eprintln!("Invalid option!");
            exit(1)
        }
    }
}
