#![allow(non_snake_case)]
#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]
#![allow(unused)]
#![deny(clippy::perf)]
#![deny(clippy::pedantic)]
use crate::national_rail;
use owo_colors::OwoColorize;
use serde::Deserialize;
use serde_json::{Error, from_str};
use std::{
    collections::HashMap,
    hash::Hash,
    io::{self, stdin},
    process::exit,
};
use windows::Devices::Geolocation::Geolocator;
#[derive(Hash, Eq, PartialEq, PartialOrd, Ord)]
struct Arrival {
    Destination: String,
    Line: String,
    Times: Vec<u32>,
}

impl Arrival {
    fn print(&mut self) {
        self.Times.truncate(2);
        let times_str: Vec<String> = self.Times.iter().map(|t| t.to_string()).collect();
        println!(
            "{} to {} arriving in {} mins\n",
            self.Line.bold(),
            self.Destination.bold(),
            times_str.join(", ").bold()
        );
    }

    fn new(Line: String, Destination: String) -> Arrival {
        Arrival {
            Destination,
            Line,
            Times: Vec::with_capacity(2),
        }
    }

    fn add_times(&mut self, time: u32) {
        self.Times.push(time);
    }
    fn order(&mut self) {}
}
///Groups ArrivalData structs into a single Arrival struct for each line + destination in order to
///make the ui less cluttered for the user
///Args : Vec<ArrivalData>
///Returns : Vec<Arrival>
///Possible Errors:
///No destinationName leading to user being shown "No destination"
fn group(data: Vec<ArrivalData>) -> Vec<Arrival> {
    // Map each (line, destination) pair to an Arrival
    let mut map: HashMap<(String, String), Arrival> = HashMap::new();

    for i in data {
        let dest = i
            .destinationName
            .unwrap_or_else(|| "No destination".to_string());
        let key = (i.lineName.clone(), dest.clone());

        map.entry(key)
            .or_insert_with(|| Arrival::new(i.lineName, dest))
            .add_times((i.timeToStation as f32 / 60.0).round() as u32);
    }

    let mut arrivals: Vec<Arrival> = map.into_values().collect();
    arrivals.sort_by_key(|a| a.Line.clone()); // sorts alphabetically by Line
    arrivals
}

#[derive(Deserialize)]
struct Status_Child {
    reason: Option<String>,
    statusSeverityDescription: String,
}

#[derive(Deserialize)]
struct Status_Parent {
    name: String,
    lineStatuses: Vec<Status_Child>,
}

#[derive(Deserialize)]
struct child {
    naptanId: String,
}

#[derive(Deserialize)]
struct parentchildren {
    children: Vec<child>,
}

#[derive(Debug, Deserialize, Default, PartialEq, PartialOrd)]
struct ArrivalData {
    stationName: String,
    lineName: String,
    timeToStation: u32,
    destinationName: Option<String>,
}

#[derive(Deserialize)]
struct matches {
    id: String,
}

#[derive(Deserialize)]
struct Name_Search {
    matches: Vec<matches>,
}

#[derive(Debug)]
struct requireddata {
    disruption: String,
    distype: String,
}
///Handles input when the user chooses arrivals for TFL services
///Possible Errors:
///Fails to read user input
pub async fn handlearrival() {
    let mut choice = String::new();
    println!("1 - TFL services\n2 - National rail services");
    io::stdin()
        .read_line(&mut choice)
        .expect("Failed to read input");
    let choice = choice.trim().parse::<u32>().expect("failed to parse input");
    if choice == 2 {
        national_rail::handle_input().await;
        exit(0);
    }
    let mut name = String::new();
    println!("Give the stop name you want the arrivals for");
    io::stdin()
        .read_line(&mut name)
        .expect("Failed to read input");
    let id = get_id(&name).await;
    for i in id {
        let data = get_arrival_data(&i, &name).await;
        let groups = group(data);
        for mut arrival in groups {
            arrival.print();
        }
    }
}

async fn get_arrival_data(id: &str, _name: &str) -> Vec<ArrivalData> {
    let url = format!(
        "https://api.tfl.gov.uk/stopPoint/{id}/Arrivals?app_id=departures&app_key=f006dfa6d16c4c71acfe88acda6bb157"
    );
    let reqwest = match reqwest::get(url).await {
        Ok(T) => T,
        Err(E) => {
            println!("Failed to make request");
            exit(1);
        }
    };
    let request = match reqwest.text().await {
        Ok(T) => T,
        Err(E) => {
            println!("Failed to convert request into text");
            exit(1);
        }
    };

    let mut data: Vec<ArrivalData> = serde_json::from_str(&request).unwrap();
    data.sort_by_key(|i| i.timeToStation);
    data
}

pub async fn handledisruption() {
    println!("1 - Rail services(Run by TFL)\n2 - Other\n3 - National rail services");
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    let data =
        match input.trim().parse::<u32>().unwrap() {
            1 => getdata(
                "https://api.tfl.gov.uk/Line/Mode/tube,overground,dlr,tram,elizabeth-line/status",
            )
            .await,
            3 => {
                national_rail::disruption().await;
                exit(0);
            }
            _ => {
                let mut route = String::new();
                println!("What line / bus would you like the status of");
                io::stdin().read_line(&mut route).unwrap_or_else(|_| 0);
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

async fn get_id(name: &str) -> Vec<String> {
    let name = name.replace(" ", "%20");
    let url = format!(
        "https://api.tfl.gov.uk/StopPoint/Search/{name}?app_id=departures&app_key=f006dfa6d16c4c71acfe88acda6bb157"
    );
    let reqwest = reqwest::get(url).await.unwrap().text().await.unwrap();
    let data: Name_Search = serde_json::from_str(&reqwest).unwrap();
    let mut ids = Vec::new();
    let id = data.matches[0].id.clone();
    ids.push(id.clone());
    let url = format!(
        "https://api.tfl.gov.uk/StopPoint/{id}?app_id=departures&app_key=f006dfa6d16c4c71acfe88acda6bb157"
    );
    let reqwest = reqwest::get(url)
        .await
        .expect("Failed to make request")
        .text()
        .await
        .expect("Failed to convert response to text");
    let data: parentchildren = serde_json::from_str(&reqwest).unwrap();
    for i in data.children {
        ids.push(i.naptanId);
    }
    ids
}

async fn getdata(url: &str) -> Vec<(String, requireddata)> {
    let reqwest = reqwest::get(url).await.unwrap().text().await.unwrap();
    let moredata: Vec<Status_Parent> = serde_json::from_str(&reqwest).unwrap();

    let mut results = Vec::new();
    for parent in moredata {
        for status in parent.lineStatuses {
            results.push((
                parent.name.clone(),
                requireddata {
                    disruption: status
                        .reason
                        .unwrap_or_else(|| "No details provided".to_string()),
                    distype: status.statusSeverityDescription.clone(),
                },
            ));
        }
    }
    results
}

pub async fn handlecrowding() {
    let mut station = String::new();
    println!("What station would you like crowding infomation for?");
    io::stdin()
        .read_line(&mut station)
        .expect("Failed to read input");
    let mut id = get_id(&station.trim()).await;
    id.truncate(1);
    for i in id {
        print!("{} station is ", station.trim());
        get_crowding_data(&i).await.print();
    }
}
async fn get_crowding_data(id: &str) -> crowding {
    let text = reqwest::get(format!("https://api.tfl.gov.uk/crowding/{}/Live", id))
        .await
        .expect("Failed to make reqwest")
        .text()
        .await
        .expect("Failed to convert response to text");
    let json: response =
        serde_json::from_str(&text).expect("failed to deserialise response into JSON");
    let crowding = match json.percentageOfBaseline {
        p if p < 0.3 => crowding::Quiet,
        p if p < 0.6 => crowding::Moderate,
        p if p < 1.0 => crowding::Busy,
        _ => crowding::Unknown,
    };
    return crowding;
}
#[derive(Debug, Deserialize)]
struct response {
    percentageOfBaseline: f32,
}

async fn get_location() -> String {
    let locator = Geolocator::new().expect("Failed to create geolocator");
    let location = locator
        .GetGeopositionAsync()
        .unwrap()
        .await
        .expect("Failed to get location");
    let coordinates = location.Coordinate().expect("Failed to get coordinate");
    let long = coordinates.Longitude().expect("Failed to get longditude");
    let lat = coordinates.Latitude().expect("Failed to get latitude");
    return format!("{} , {}", lat, long);
}

enum crowding {
    Quiet,
    Moderate,
    Busy,
    Unknown,
}
impl crowding {
    fn print(&self) {
        match self {
            Self::Quiet => println!("{}", "Quiet".bright_green()),
            Self::Moderate => println!("{}", "Moderate".bright_yellow()),
            Self::Busy => println!("{}", "Busy".bright_red()),
            Self::Unknown => println!("Unknown"),
        }
    }
}
///This funcion plans the journey by making calls to TFL's journey planner api for infomation
///```
///use status::tfl ;
///tfl::journey_planner("SW11 4LY" , "SW1A 0AA");
///```
pub async fn journey_planner(postcode1: &str, postcode2: &str) {
    let mut mode = String::new();
    println!("Would you like to go by:\n1 : Walking\n2 : Taking public transport ");
    io::stdin()
        .read_line(&mut mode)
        .expect("Failed to read input");
    let mode = mode
        .trim()
        .parse::<u8>()
        .expect("Failed to parse input into u8");
    let postcode1 = postcode1.trim().replace(" ", "%20");
    let postcode2 = postcode2.trim().replace(" ", "%20");

    let url = match mode {
        1 => format!(
            "https://api.tfl.gov.uk/Journey/JourneyResults/{postcode1}/to/{postcode2}?mode=walking&walkingSpeed=Average&nationalSearch=true"
        ),
        2 => format!(
            "https://api.tfl.gov.uk/Journey/JourneyResults/{postcode1}/to/{postcode2}?mode=bus%2Coverground%2Ctube%2Cnational-rail%2Cdlr%2Ccable-car%2Ctram%2Celizabeth-line&walkingSpeed=Average&nationalSearch=true"
        ),
        _ => {
            exit(1);
        }
    };
    let text = reqwest::get(url)
        .await
        .expect("Failed to make request")
        .text()
        .await
        .expect("Failed to convert reponse to text");
    let json: Result<journeys, Error> = serde_json::from_str(&text);
    if json.is_err() {
        handle_disambiguation(&text, &postcode1, &postcode2).await;
        exit(0);
    }
    let json = json.unwrap();
    json.print();
}

async fn handle_disambiguation(json: &str, from: &str, to: &str) {
    let json: disambiguation_response = from_str(json).expect("Failed to deserialize");
    let mut from = from.to_string();
    let mut to = to.to_string();
    if json.fromLocationDisambiguation.is_some() {
        if &json.fromLocationDisambiguation.clone().unwrap().matchStatus == "list" {
            let mut options = Vec::new();
            let mut num = 1;
            for i in json
                .clone()
                .fromLocationDisambiguation
                .unwrap()
                .disambiguationOptions
                .expect("Failed to unwrap disambiguation function 1 ")
            {
                options.push(format!(
                    "{} - {} : {}",
                    num, i.place.placeType, i.place.commonName
                ));
                num = num + 1;
            }
            let string = options.join("\n\n");
            let mut input = String::new();
            println!(
                "Which option would you like please pick a number:\n{}",
                string
            );
            io::stdin().read_line(&mut input);
            let input = input.trim().parse::<u32>().unwrap();
            let input = input - 1;
            from = json
                .clone()
                .fromLocationDisambiguation
                .unwrap()
                .disambiguationOptions
                .expect("Failed to unwrap disambiguation options 2 ")
                .get(input as usize)
                .expect("Get function failed")
                .parameterValue
                .clone();
        }
    }
    if json.toLocationDisambiguation.is_some() {
        if &json.toLocationDisambiguation.clone().unwrap().matchStatus == "list" {
            let mut num = 1;
            let mut options = Vec::new();
            for i in json
                .clone()
                .toLocationDisambiguation
                .unwrap()
                .disambiguationOptions
                .expect("Failed to unwrap disambiguation options 3  ")
            {
                options.push(format!(
                    "{} - {} : {}",
                    num, i.place.placeType, i.place.commonName
                ));
                num = num + 1;
            }
            let string = options.join("\n\n");
            let mut input = String::new();
            println!(
                "Which option would you like please pick a number:\n{}",
                string
            );
            io::stdin().read_line(&mut input).unwrap();
            let input = input.trim().parse::<u32>().unwrap() - 1;
            to = json
                .clone()
                .toLocationDisambiguation
                .unwrap()
                .disambiguationOptions
                .expect("Failed to unwrap disambiguation options 4")
                .get(input as usize)
                .expect("Get function failed")
                .parameterValue
                .clone();
        }
    }
    Box::pin(journey_planner(&from, &to)).await;
}

#[derive(Debug, Deserialize, Clone)]
struct disambiguation_response {
    toLocationDisambiguation: Option<disambiguation>,
    fromLocationDisambiguation: Option<disambiguation>,
}

#[derive(Debug, Deserialize, Clone)]
struct disambiguation {
    disambiguationOptions: Option<Vec<Options>>,
    matchStatus: String,
}

#[derive(Debug, Deserialize, Clone)]
struct Options {
    place: place,
    parameterValue: String,
}
#[derive(Debug, Deserialize, Clone)]
struct place {
    placeType: String,
    commonName: String,
}

#[derive(Debug, Deserialize)]
struct journeys {
    journeys: Vec<journey>,
    journeyVector: journey_vector,
}
impl journeys {
    fn print(&self) {
        let journey = &self.journeys[0];
        let legs = &journey.legs;
        for i in legs {
            println!("{}\nSteps:", i.instruction.summary);
            if i.instruction.steps.is_some() {
                for x in i.instruction.clone().steps.unwrap().clone() {
                    println!("{} {}\n", x.turnDirection, x.description);
                }
            } else {
                println!("None");
            }
            println!(
                "Duration : {}\n-------------------------------",
                i.duration.unwrap()
            );
        }
    }
}
#[derive(Debug, Deserialize)]
struct journey_vector {
    from: String,
    to: String,
}

#[derive(Debug, Deserialize)]
struct journey {
    duration: Option<u32>,
    legs: Vec<leg>,
}

#[derive(Debug, Deserialize)]
struct leg {
    instruction: instruction,
    duration: Option<u32>,
}

#[derive(Debug, Deserialize, Clone)]
struct instruction {
    summary: String,
    detailed: String,
    steps: Option<Vec<step>>,
}

#[derive(Debug, Deserialize, Clone)]
struct step {
    turnDirection: String,
    description: String,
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
