use serde::Deserialize;

#[derive(Deserialize)]
pub struct TrafficHistory {
    pub interfaces: Vec<Interface>,
}

#[derive(Deserialize)]
pub struct Interface {
    #[serde(alias = "name")]
    pub id: Option<String>,
    pub traffic: Traffic,
}

#[derive(Deserialize)]
pub struct Traffic {
    pub month: Vec<Month>,
}

#[derive(Deserialize)]
pub struct Month {
    pub rx: u64,
    pub tx: u64,
    pub date: Date,
}

#[derive(Deserialize)]
pub struct Date {
    pub year: i16,
    pub month: u8,
}
