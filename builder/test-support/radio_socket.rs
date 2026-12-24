//! The stand-in deliberations of `radio_rooms.rs`, answered on a home folder's Radio socket.
use super::radio_rooms::{Convening, RadioRooms};
use radio_client::{OPS, PROTOCOL_MAJOR, PROTOCOL_MINOR, Request, Response};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

pub struct RadioSocket {
    pub rooms: Arc<Mutex<RadioRooms>>,
    /// Every op asked, in order.
    pub asked: Arc<Mutex<Vec<String>>>,
    /// An op to refuse, and the phrase it is refused with.
    pub refuses: Arc<Mutex<Option<(&'static str, &'static str)>>>,
    socket: PathBuf,
    ended: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RadioSocket {
    pub fn listen(home: &Path) -> Self {
        let socket = radio_client::socket_path(home);
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let rooms = Arc::new(Mutex::new(RadioRooms::default()));
        let ended = Arc::new(AtomicBool::new(false));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let refuses = Arc::new(Mutex::new(None));
        let (served, over) = (Arc::clone(&rooms), Arc::clone(&ended));
        let (log, refused) = (Arc::clone(&asked), Arc::clone(&refuses));
        let thread = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if over.load(Ordering::SeqCst) {
                    return;
                }
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let mut request: Value = serde_json::from_str(&line).unwrap();
                // The envelope's version is the wire's, and no part of a request.
                let version = request.as_object_mut().unwrap().remove("v");
                assert_eq!(version, Some(json!(PROTOCOL_MAJOR)));
                let op = request["op"].as_str().unwrap().to_owned();
                log.lock().unwrap().push(op.clone());
                let answer = match *refused.lock().unwrap() {
                    Some((other, phrase)) if other == op => json!({"ok": false, "error": phrase}),
                    _ => answer(&mut served.lock().unwrap(), request),
                };
                let _ = stream.write_all(format!("{answer}\n").as_bytes());
            }
        });
        Self {
            rooms,
            asked,
            refuses,
            socket,
            ended,
            thread: Some(thread),
        }
    }
}

impl Drop for RadioSocket {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        // Wakes the thread. With the socket's folder already gone, nothing can, so it isn't waited on.
        let woken = UnixStream::connect(&self.socket).is_ok();
        let _ = std::fs::remove_file(&self.socket);
        if let Some(thread) = self.thread.take().filter(|_| woken) {
            let _ = thread.join();
        }
    }
}

fn answer(rooms: &mut RadioRooms, request: Value) -> Value {
    let request = serde_json::from_value(request).unwrap();
    match respond(rooms, request) {
        Ok(response) => serde_json::to_value(Response {
            ok: true,
            ..response
        })
        .unwrap(),
        Err(phrase) => json!({"ok": false, "error": phrase}),
    }
}

fn respond(rooms: &mut RadioRooms, request: Request) -> Result<Response, String> {
    let mut answer = Response::default();
    match request {
        Request::Hello {} => {
            return Ok(serde_json::from_value(json!({"ok": true, "radio": "0.4.0",
                "protocol": {"major": PROTOCOL_MAJOR, "minor": PROTOCOL_MINOR},
                "majors": [PROTOCOL_MAJOR], "ops": OPS}))
            .unwrap());
        }
        Request::Register { app, members, .. } => rooms.register(
            &app,
            serde_json::from_value(serde_json::to_value(members).unwrap()).unwrap(),
        ),
        Request::ListRooms { after, limit, .. } => {
            let after = after.unwrap_or_default();
            let listed = rooms.rooms.iter().filter(|(id, _)| **id > after);
            let page = listed.map(|(id, room)| radio_client::Room {
                network: None,
                scope: None,
                id: id.clone(),
                home: "stand-in".into(),
                title: room.title.clone(),
                created: 0.0,
                last_seq: room.messages.len() as u64,
            });
            answer.rooms = Some(page.take(limit.unwrap_or(500) as usize).collect());
        }
        Request::DeliberationConvene {
            room,
            title,
            kind,
            n,
            seats,
            time_box,
            ..
        } => rooms.convene(
            &room,
            Convening {
                title,
                kind,
                n,
                seats,
                time_box,
            },
        )?,
        Request::DeliberationTurn {
            room, author, body, ..
        } => {
            rooms.turn(&room, &author, &body)?;
            answer.deliberation = Some(rooms.state(&room)?);
        }
        Request::DeliberationStep { room, author, .. } => {
            rooms.step(&room, &author)?;
            answer.deliberation = Some(rooms.state(&room)?);
        }
        Request::DeliberationTimeBox { room, time_box, .. } => {
            rooms.time_box(&room, &time_box)?;
            answer.deliberation = Some(rooms.state(&room)?);
        }
        Request::DeliberationState { room, .. } => {
            answer.deliberation = Some(rooms.state(&room)?);
        }
        Request::DeliberationResult { room, .. } => {
            let (result, markdown) = rooms.result(&room)?;
            answer.result = Some(result);
            answer.markdown = Some(markdown);
        }
        Request::Read { room, since, .. } => {
            let since = since.unwrap_or(0);
            let messages = rooms.room(&room)?.messages.clone();
            answer.messages = Some(messages.into_iter().filter(|m| m.seq > since).collect());
        }
        other => return Err(format!("the stand-in has no {other:?}")),
    }
    Ok(answer)
}
