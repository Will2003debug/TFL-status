use crate::national_rail::{disruption, handle_input};
use crate::tfl::{
    get_arrival_data, get_crowding_data, get_id, get_location, getdata, group, journey_planner,
};
use std::io::stdin;
use std::process::exit;
///Handles input when the user chooses arrivals for TFL services
///Possible Errors:
///Fails to read user input
pub async fn handlearrival() {
    let mut choice = String::new();
    println!("1 - TFL services\n2 - National rail services");
    stdin()
        .read_line(&mut choice)
        .expect("Failed to read input");
    let choice = choice.trim().parse::<u32>().expect("failed to parse input");
    if choice == 2 {
        handle_input().await;
        exit(0);
    }
    let mut name = String::new();
    println!("Give the stop name you want the arrivals for");
    stdin().read_line(&mut name).expect("Failed to read input");
    let id = get_id(&name).await;
    for i in id {
        let data = get_arrival_data(&i, &name).await;
        let groups = group(data);
        for mut arrival in groups {
            arrival.print();
        }
    }
}

///Handles user input in order to get disruption data
pub async fn handledisruption() {
    println!("1 - Rail services(Run by TFL)\n2 - Other\n3 - National rail services");
    let mut input = String::new();
    stdin().read_line(&mut input).unwrap();
    let data =
        match input.trim().parse::<u32>().unwrap() {
            1 => getdata(
                "https://api.tfl.gov.uk/Line/Mode/tube,overground,dlr,tram,elizabeth-line/status",
            )
            .await,
            3 => {
                disruption().await;
                exit(0);
            }
            _ => {
                let mut route = String::new();
                println!("What line / bus would you like the status of");
                stdin().read_line(&mut route).unwrap_or_else(|_| 0);
                let route = route.trim();
                getdata(&format!("https://api.tfl.gov.uk/Line/{route}/Status")).await
            }
        };

    for (line_name, item) in data {
        if item.distype != "Good Service" {
            println!("\nLine: {}", line_name);
            println!("Status: {}", item.distype);
            println!("Reason: {}", item.disruption);
        }
    }
    if input.trim().parse::<u32>().unwrap() == 1 {
        println!("\n\nGood Service on all other lines");
    }
}

///Handles user input in order to get crowding infomation about a station that the user selects
pub async fn handlecrowding() {
    let mut station = String::new();
    println!("What station would you like crowding infomation for?");
    stdin()
        .read_line(&mut station)
        .expect("Failed to read input");
    let mut id = get_id(&station.trim()).await;
    id.truncate(1);
    for i in id {
        print!("{} station is ", station.trim());
        get_crowding_data(&i).await.print();
    }
}

///This function handles user input in order to provide the user with directions to get to a
///certain destination
pub async fn handle_journey() {
    let mut start = String::new();
    let mut end = String::new();
    println!("Enter your starting location (Press 1 to select your current location):");
    stdin().read_line(&mut start).expect("Failed to read input");
    let mut start = start.trim().to_string();
    if start == "1".to_string() {
        start = get_location().await;
    }

    println!("Enter your Destination:");
    stdin().read_line(&mut end).expect("Failed to read input");
    let mut end = end.trim().to_string();
    if end == "1".to_string() {
        end = get_location().await;
    }
    journey_planner(&start.trim(), &end.trim()).await;
}
