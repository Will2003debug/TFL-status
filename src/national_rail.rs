#![allow(non_snake_case)]
#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]
#![allow(unused)]
#![deny(clippy::perf)]
#![deny(clippy::pedantic)]

use jaro_winkler::jaro_winkler;
use owo_colors::{OwoColorize, Style};
use reqwest::{
    Client,
    header::{ACCEPT, ACCEPT_CHARSET, ACCESS_CONTROL_ALLOW_CREDENTIALS},
};
use serde::Deserialize;
use serde_json::from_str;
use std::{io, sync::LazyLock};
use tokio::fs::File;
#[derive(Deserialize, PartialEq, Eq)]
#[doc(hidden)]
pub struct Station {
    crsCode: String,

    stationName: String,
}
#[derive(Deserialize)]
struct Response {
    trainServices: Vec<Service>,
}
#[derive(Debug, Deserialize, Clone)]
struct subsequentCallingPoints {
    callingPoint: Vec<Calling_point>,
}
#[derive(Deserialize)]
struct Service {
    subsequentCallingPoints: Vec<subsequentCallingPoints>,
    std: String,
    etd: String,
    platform: Option<String>,
    operator: String,
    isCancelled: bool,
    length: u32,
    destination: Vec<destination>,
}
const crs_codes: LazyLock<String> = LazyLock::new(|| {
    tokio::task::block_in_place(|| {
        reqwest::blocking::get(
            "https://raw.githubusercontent.com/davwheat/uk-railway-stations/main/stations.json",
        )
        .expect("Failed to get stations.\nNo internet")
        .text()
        .expect("Failed to convert to text")
    })
});

impl Service {
    fn print(&self) {
        let mut stations = Vec::with_capacity(self.subsequentCallingPoints.len());
        let callingpoints = &self.subsequentCallingPoints[0].callingPoint;
        for i in callingpoints {
            stations.push(i.locationName.clone().unwrap_or("unknown".to_string()));
        }
        let stations = stations.join(",");
        let style = match self.etd.as_str() {
            "On time" => Style::new().bright_green(),
            _ => Style::new().bright_red().bold(),
        };

        println!(
            "\n{}  {}  {} {}  {}\n{} {} {} {}\n{} {}\n",
            self.std.truecolor(255, 165, 0).bold(),
            self.destination[0]
                .locationName
                .clone()
                .unwrap_or("unknown".to_string())
                .truecolor(255, 165, 0)
                .bold(),
            "platform".truecolor(255, 165, 0),
            self.platform
                .clone()
                .unwrap_or("Unknown".to_string())
                .truecolor(255, 165, 0)
                .bold(),
            self.etd.style(style),
            self.operator.truecolor(255, 165, 0).bold(),
            "service formed of".truecolor(255, 165, 0),
            self.length.truecolor(255, 165, 0).bold(),
            "coaches".truecolor(255, 165, 0),
            "calling at: ".truecolor(255, 165, 0),
            stations.truecolor(255, 165, 0).bold(),
        );
    }
}

#[derive(Debug, Deserialize)]
struct destination {
    locationName: Option<String>,
}
#[derive(Deserialize, Clone, Debug)]
struct Calling_point {
    locationName: Option<String>,
}

///Gets arrivals for national rail services using the a stations CRS code
///Possible errors:
///Fails to make request
///Fails to convert response to text
pub async fn get_arrivals(code: &str) {
    let client = reqwest::Client::new();
    let text = client.get(format!("https://api1.raildata.org.uk/1010-live-departure-board-dep1_2/LDBWS/api/20220120/GetDepBoardWithDetails/{code}")).header(ACCEPT, "application/json").header("x-apikey","oJGHSwevS01iOjOuyAGA7nHnveLq0iLnaIfMkemTbiGhq6gD").send().await.expect("Failed to query api").text().await.expect("failed to convert response to text");
    let json: Response = serde_json::from_str(&text).expect("Failed to deserialise json");
    let services = json.trainServices;
    let services = services
        .into_iter()
        .filter(|i| i.isCancelled == false)
        .collect::<Vec<Service>>();
    for i in services {
        i.print();
    }
}
///Gets arrival from a national rail station to another national rail station using both of the
///station's CRS codes
///Possible errors:
///Fails to make request
///Fails to convert response to text
///Fails to deserialise JSON
pub async fn get_arrivals_to_station(code: &str, code2: &str) {
    let client = reqwest::Client::new();
    let text = client.get(format!("https://api1.raildata.org.uk/1010-live-departure-board-dep1_2/LDBWS/api/20220120/GetDepBoardWithDetails/{code}?filterCrs={code2}&filterType=to")).header(ACCEPT, "application/json").header("x-apikey","oJGHSwevS01iOjOuyAGA7nHnveLq0iLnaIfMkemTbiGhq6gD").send().await.expect("Failed to query api").text().await.expect("failed to convert response to text");
    let json: Result<Response, serde_json::Error> = serde_json::from_str(&text);
    let json: Response = match json {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    };
    let services = json.trainServices;
    let services = services
        .into_iter()
        .filter(|i| i.isCancelled == false)
        .collect::<Vec<Service>>();
    for i in services {
        i.print();
    }
}
use tokio::io::AsyncReadExt;

///Obtains 3 letter station code from station name provided by the user

async fn get_code(name: &str) -> String {
    let codes = get_possiblitys(name).await;
    return disambiguation(codes);
}
///Gets all of the possible codes from a list of the codes of all the uk stations
///```
/// # use tokio::runtime::Runtime;
/// use status::national_rail::get_possiblitys;
/// # let rt = Runtime::new().unwrap();
/// # async fn run() {
/// get_possiblitys("Battersea park").await ;
/// # }
/// # rt.block_on(run());
/// ```
#[doc(hidden)]
pub async fn get_possiblitys(name: &str) -> Vec<Station> {
    let mut codes: Vec<Station> =
        serde_json::from_str(&*crs_codes).expect("failed to deserialize station json");

    codes.sort_by_cached_key(|i| {
        (jaro_winkler(&name.to_lowercase(), &i.stationName.to_lowercase()) * 1000.0) as i64
    });
    return codes;
}
///Asks the user which of the possible stations they would like to select

fn disambiguation(mut codes: Vec<Station>) -> String {
    let mut input = String::new();
    codes.reverse();
    codes.truncate(3);
    println!("Which station would you like arrivals for:");
    for i in &codes {
        println!(
            "{} : {}",
            codes.iter().position(|a| a == i).unwrap(),
            i.stationName
        );
    }
    println!("Enter number of station:");
    std::io::stdin()
        .read_line(&mut input)
        .expect("Failed to read user input");
    let input = input
        .trim()
        .parse::<u32>()
        .expect("Failed to parse user input into u32");
    let best_match = &codes[input as usize];
    println!("results for {}", best_match.stationName);
    let best_match = best_match.crsCode.clone();
    best_match
}

pub async fn disruption() {
    let mut input = String::new();
    println!("Which station would you like disruptions for");
    io::stdin()
        .read_line(&mut input)
        .expect("Failed to read user input");
    let code = get_code(&input.trim()).await;
    let url = format!(
        "https://api1.raildata.org.uk/1010-disruptions-experience-api-11_0/stations/disruptions/incidents?crsCode={}",
        code
    );
    let response = Client::new()
        .get(url)
        .header(
            "x-apikey",
            "ZnmaPfyOzIj8TNXIJFbC3eNT1IrTWYdPrPZ8fTQpkBsxqDjg",
        )
        .header("content-type", "application/json")
        .send()
        .await
        .expect("Failed to get response")
        .text()
        .await
        .expect("Failed to get response text");
    let json: Vec<disruption_response> = from_str(&response).expect("Failed to deserialize text");

    if &json[0].disruptions.is_none() == &true {
        println!("No disruptions found");
        return;
    }

    for i in json[0].disruptions.clone().unwrap() {
        let mut operator = String::new();
        for a in i.affectedOperators {
            operator.push_str(&format!("{},", a.tocName));
        }
        let mut routes = String::new();
        for b in i.affectedRoutes {
            routes.push_str(&format!("{},", b.routeDetails));
        }
        println!(
            "Disruption:\nSummary : {}\nAffected operators : {}\nAffected routes : {} ",
            i.summary, operator, routes
        );
    }
}
#[derive(Deserialize)]
struct disruption_response {
    crsCode: String,
    disruptions: Option<Vec<disruption>>,
}
#[derive(Deserialize, Clone)]
struct disruption {
    summary: String,
    affectedOperators: Vec<operator>,
    affectedRoutes: Vec<route>,
}

#[derive(Debug, Deserialize, Clone)]
struct operator {
    tocName: String,
}
#[derive(Deserialize, Clone)]
struct route {
    routeDetails: String,
}

fn fuzz(string1: String, string2: String) -> i64 {
    let mut score = 0 as i64;
    for (a, b) in string1.chars().zip(string2.chars()) {
        if a == b {
            score += 100;
        }
    }
    if string1.contains(&string2) {
        score += 1000;
    }
    return score / string1.len() as i64;
}

//########################################################
///Handles input if the user chooses arrivals for national rail services
///Possible Errors:
///Fails to read input
///Fails to parse input into u32
pub(crate) async fn handle_input() {
    let mut input = String::new();
    println!("1-Arrivals at a station\n2-Arrivals as a station to a station");
    io::stdin()
        .read_line(&mut input)
        .expect("failed to read input");
    let num = input.trim().parse::<u32>().expect("failed to parse input");
    if num == 1 {
        let mut station = String::new();
        println!("What station would you like arrivals for?");
        io::stdin()
            .read_line(&mut station)
            .expect("failed to read input");
        let code = get_code(&station).await;
        get_arrivals(&code).await;
    } else if num == 2 {
        let mut start_station = String::new();
        let mut end_station = String::new();
        println!("What is your starting station");
        io::stdin()
            .read_line(&mut start_station)
            .expect("Failed to read input");
        println!("What is your destination station?");
        io::stdin()
            .read_line(&mut end_station)
            .expect("Failed to read input");
        let start_code = get_code(&start_station).await;
        let end_code = get_code(&end_station).await;
        get_arrivals_to_station(&start_code, &end_code).await;
    }
}
///Gets info about a national rail station using its CRS code
///Possible errors:
///Fails to make request
///Fails to convert response to text
///Fails to deserialise JSON
///```
///use status::national_rail::station_info ;
///station_info("BAK");
///```
pub fn station_info(code: &str) {
    let client = reqwest::blocking::Client::new();
    let data = client.get("");
}
