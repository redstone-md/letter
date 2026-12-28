//! A DNS server on this computer that knows a few keys.

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex, atomic::AtomicUsize, atomic::Ordering},
};

use hickory_resolver::proto::{
    op::{Message, MessageType, ResponseCode},
    rr::{RData, Record, rdata::TXT},
};
use letter_mail::DnsServers;
use tokio::net::UdpSocket;

#[derive(Default)]
struct Zone {
    /// The text of a name, and for how many seconds it may be kept.
    records: Mutex<HashMap<String, (String, u32)>>,
    questions: AtomicUsize,
}

pub struct Dns {
    zone: Arc<Zone>,
    address: SocketAddr,
}

impl Dns {
    pub async fn start() -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").await.expect("a socket");
        let address = socket.local_addr().expect("an address");
        let zone = Arc::new(Zone::default());
        tokio::spawn(serve(socket, zone.clone()));
        Self { zone, address }
    }

    pub fn servers(&self) -> DnsServers {
        DnsServers::At(self.address)
    }

    pub fn publish(&self, name: &str, record: &str) {
        self.publish_for(name, record, 3600);
    }

    pub fn publish_for(&self, name: &str, record: &str, seconds: u32) {
        let mut records = self.zone.records.lock().expect("the zone");
        records.insert(format!("{name}."), (record.to_owned(), seconds));
    }

    pub fn withdraw_all(&self) {
        self.zone.records.lock().expect("the zone").clear();
    }

    /// Names that were asked for so far.
    pub fn questions(&self) -> usize {
        self.zone.questions.load(Ordering::SeqCst)
    }
}

async fn serve(socket: UdpSocket, zone: Arc<Zone>) {
    let mut buffer = [0; 1500];
    while let Ok((length, client)) = socket.recv_from(&mut buffer).await {
        let Ok(question) = Message::from_vec(&buffer[..length]) else {
            continue;
        };
        zone.questions.fetch_add(1, Ordering::SeqCst);
        let answer = answer(&question, &zone);
        let bytes = answer.to_vec().expect("an answer");
        socket.send_to(&bytes, client).await.expect("a client");
    }
}

fn answer(question: &Message, zone: &Zone) -> Message {
    let mut answer = question.clone();
    answer.metadata.message_type = MessageType::Response;
    answer.metadata.recursion_available = true;
    let name = question.queries[0].name().clone();
    let records = zone.records.lock().expect("the zone");
    match records.get(&name.to_string().to_lowercase()) {
        Some((text, seconds)) => {
            // One string of a record holds no more than 255 bytes.
            let text = TXT::try_new(text.as_bytes().chunks(255)).expect("a text");
            answer.add_answer(Record::from_rdata(name, *seconds, RData::TXT(text)));
        }
        None => answer.metadata.response_code = ResponseCode::NXDomain,
    }
    answer
}
