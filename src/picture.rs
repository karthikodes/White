//! A board as a picture. `make` is what every export goes through. `of_lines` is for `white picture`: lines in, a picture out. It keeps no
//! board, starts nothing and leaves nothing behind.

use crate::chalk::Reader;
use crate::draw::{self, Ground};
use crate::hub::{Draw, Hub};
use crate::model::Board;
use crate::paint::{of, paper};
use crate::store::Keeper;
use crate::{check, pdf, tools, unfold, web};
use serde_json::{Value, json};
use std::path::PathBuf;

/// What kind of file it is, its ending, how large the board is, and the file.
pub type Made = (&'static str, &'static str, (f64, f64), Vec<u8>);

/// The name of a page, what is seen of it, and where its files are.
pub type Page = (String, Board, PathBuf);

/// `ask` is what the Export window asks for, see `web::export`.
pub fn make(pages: &[Page], ask: &Value, title: &str) -> Result<Made, String> {
    let first = &pages.first().ok_or("There is nothing on it yet.")?.1;
    let kind = ask["kind"].as_str().unwrap_or("png");
    let sharp = ask["sharp"].as_f64().unwrap_or(2.0).clamp(0.1, 8.0);
    let behind = match (ask["ground"] == json!(false) || kind == "pdf", sharp > 2.0) {
        (true, _) => Ground::Nothing,
        (_, true) => Ground::Smooth,
        _ => Ground::Whole,
    };
    // Paper is white, unless somebody has chosen the colours of this board.
    let on_paper = kind == "pdf" || ask["paper"] == json!(true);
    let own = first.snug && on_paper;
    let behind = if own && kind == "pdf" && !first.palette.is_empty() { Ground::Plain } else { behind };
    let look = if own { of(first, "day") } else if on_paper { paper() } else { of(first, ask["look"].as_str().unwrap_or("")) };
    let all: Vec<draw::Picture> = pages.iter().map(|(_, b, files)| draw::svg_on(b, None, look, kind == "svg", files, behind)).collect();
    let one = &all[0];
    let size = (one.area.w, one.area.h);
    Ok(match kind {
        "pdf" => ("application/pdf", "pdf", size, pdf::write(&all, title)?),
        "svg" => ("image/svg+xml", "svg", size, one.svg.clone().into_bytes()),
        _ => ("image/png", "png", size, draw::png(one, sharp, ask["most"].as_f64().unwrap_or(16_000.0).clamp(16.0, 16_000.0))?),
    })
}

/// The picture of these lines, and what there is to say about them: lines that do not work, words that do not fit.
/// `name` is what the board is called if the lines do not say it.
pub fn of_lines(lines: &str, name: &str, phone: bool, ask: &Value) -> Result<(Vec<u8>, Vec<String>), String> {
    // A place that is not there: nothing is read from it, and nobody saves this board.
    let nowhere = std::env::temp_dir().join(format!("white-picture-{}", std::process::id())).join(format!("{name}.board.json"));
    let (keeper, mut saved) = Keeper::open(&nowhere)?;
    saved.board.snug = true;
    let (hub, who) = (Hub::new(keeper, saved, ""), web::visitor(None));
    let mut reader = Reader::on(&hub);
    let mut numbered = reader.number(lines);
    numbered.extend(reader.end());
    let draw = || hub.draw(&who, &mut reader, numbered, Draw { down: phone, ..Default::default() });
    let drawn = if phone { crate::compact::for_phone(draw) } else { draw() };
    let mut said = tools::remarks(&drawn);
    said.extend(tools::undrawn(&hub, &drawn));
    let (title, board) = { let s = hub.state(); (s.title.clone(), s.board.clone()) };
    if board.solids().next().is_none() {
        said.push("Nothing was drawn, so there is no picture.".into());
        return Err(said.join("\n"));
    }
    said.extend(check::worse(&Board::default(), &board, false));
    let level = ask["level"].as_u64().unwrap_or(1) as usize;
    let seen = unfold::unfold(&board, &board.tree(), None, level, &Default::default()).board;
    let made = make(&[(title.clone(), seen, hub.files())], ask, &title)?;
    Ok((made.3, said))
}
