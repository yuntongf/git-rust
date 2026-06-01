use std::collections::HashMap;
use std::io::Read;

use anyhow::{Result, anyhow};
use flate2::read::ZlibDecoder;
use reqwest::blocking;
use reqwest::header::{HeaderMap, HeaderValue};

pub fn parse_pack_raw(pack_raw: &[u8]) -> Result<HashMap<String, (u8, Vec<u8>)>> {
    // parse header
    let mut pos: &[u8] = &pack_raw;
    let header = read_n_bytes(&mut pos, 12)?;

    if &header[..4] != "PACK".as_bytes() {
        return Err(anyhow!("Pack file does not contain PACK in header"));
    }
    let num_objs: [u8; 4] = header[8..].to_vec().try_into().unwrap();
    let num_objs = u32::from_be_bytes(num_objs);

    // need to be passed as a mutable so delta objects can be resolved
    let mut pack_objs: HashMap<String, (u8, Vec<u8>)> = HashMap::new();
    let mut deltas: Vec<Delta> = vec![];

    for _ in 0..num_objs {
        parse_pack_obj(&mut pos, &mut pack_objs, &mut deltas)?;
    }

    for delta in deltas {
        match delta {
            Delta::RefDelta {
                ref_sha_str,
                src_buff_len,
                tgt_buff_len,
                insns,
            } => {
                let (obj_type, obj_raw) = pack_objs
                    .get(&ref_sha_str)
                    .ok_or(anyhow!("Cannot find base object for delt"))?;
                let base_buff = &obj_raw[obj_raw.len() - src_buff_len..];
                let mut tgt_buff = Vec::with_capacity(tgt_buff_len);
                for insn in insns {
                    match insn {
                        Insn::Copy { offset, size } => {
                            tgt_buff.extend_from_slice(&base_buff[offset..offset + size]);
                        }
                        Insn::Insert { data } => {
                            tgt_buff.extend(data);
                        }
                    }
                }
                let (sha_str, (obj_type, store)) = build_pack_obj(*obj_type, &tgt_buff)?;
                pack_objs.insert(sha_str, (obj_type, store));
            }
            _ => {
                unreachable!("Ofs delta objects are not supported yet");
            }
        }
    }

    Ok(pack_objs)
}

use crate::utils::{msb, peek_byte, read_byte, read_n_bytes, sha_encode};

fn read_pkt_line(pos: &mut &[u8]) -> Result<String> {
    let len_raw = hex::decode(&pos[..4])?;
    let len = u16::from_be_bytes(len_raw.try_into().unwrap()) as usize;
    *pos = &pos[4..];
    let data = *pos;
    // 0000/0001/0002 are special packets with no payload
    if len <= 4 {
        return Ok(String::new());
    }
    let payload_len = len - 4;
    let res = String::from_utf8_lossy(&data[..payload_len]).try_into()?;
    *pos = &data[payload_len..];
    Ok(res)
}

fn build_pkt_line(data: &str) -> Result<String> {
    let mut line_data = String::from("want ");
    line_data += data;
    line_data.push('\n');

    let len = line_data.len() + 4;
    let len_str = hex::encode(u16::to_be_bytes(len as u16));

    let mut line = len_str;
    line += &line_data;

    Ok(line)
}

pub fn discover_refs(git_url: &str) -> Result<Vec<String>> {
    let url = String::from(git_url) + "/info/refs?service=git-upload-pack";

    let client = blocking::Client::new();
    let mut resp = client.get(&url).send()?;
    let mut buff: Vec<u8> = vec![];
    resp.read_to_end(&mut buff)?;

    let mut pos: &[u8] = &buff;
    read_pkt_line(&mut pos)?; // parse header

    if read_pkt_line(&mut pos)?.len() != 0 {
        return Err(anyhow!("Expect 0000"));
    }

    let mut shas = vec![];

    while let line = read_pkt_line(&mut pos)?
        && line != ""
    {
        shas.push(String::from(&line[..40]));
    }

    Ok(shas)
}

pub fn negotiate_pack_file(git_url: &str, shas: Vec<String>) -> Result<Vec<u8>> {
    let mut buff = String::new();
    for sha in &shas {
        let line = build_pkt_line(sha)?;
        buff += &line;
    }
    buff += "0000"; // flush
    buff += "0009done\n"; // tell the server to send the packfile now

    let url = String::from(git_url) + "/git-upload-pack";

    let mut headers = HeaderMap::new();
    headers.insert(
        "Content-Type",
        HeaderValue::from_static("application/x-git-upload-pack-request"),
    );

    let client = reqwest::blocking::Client::new();
    let post_req = client.post(&url).headers(headers).body(buff);
    let mut resp = post_req.send()?;
    let mut resp_buff: Vec<u8> = vec![];

    resp.read_to_end(&mut resp_buff)?;

    let mut pos: &[u8] = &resp_buff;

    read_pkt_line(&mut pos)?; // read header
    let body = (*pos).to_vec();

    Ok(Vec::from(body))
}

#[derive(Debug)]
pub(crate) enum Insn {
    Copy { offset: usize, size: usize },
    Insert { data: Vec<u8> },
}

struct OfsDelta {}

pub(crate) enum Delta {
    RefDelta {
        ref_sha_str: String,
        src_buff_len: usize,
        tgt_buff_len: usize,
        insns: Vec<Insn>,
    },
    OfsDelta {},
}

fn read_var_len_int(pos: &mut &[u8], initial_offset: usize) -> Result<usize> {
    let mut byte = read_byte(pos)?;
    let mut mask = 1;
    for i in 1..initial_offset {
        mask |= 1 << i;
    }
    let mut sz: usize = (byte as usize) & mask;
    let mut shift = initial_offset;
    while msb(byte) {
        byte = read_byte(pos)?;
        sz |= ((byte & 0x7f) as usize) << shift;
        shift += 7;
    }
    Ok(sz)
}

impl Delta {
    fn parse_insns(pos: &mut &[u8]) -> Result<Vec<Insn>> {
        let mut insns = Vec::new();

        while pos.len() > 0 {
            let opcode = read_byte(pos)?;
            if msb(opcode) {
                let mut offset = 0usize;
                if opcode & 0x01 != 0 {
                    offset |= (read_byte(pos)? as usize) << 0;
                }
                if opcode & 0x02 != 0 {
                    offset |= (read_byte(pos)? as usize) << 8;
                }
                if opcode & 0x04 != 0 {
                    offset |= (read_byte(pos)? as usize) << 16;
                }
                if opcode & 0x08 != 0 {
                    offset |= (read_byte(pos)? as usize) << 24;
                }

                let mut size = 0usize;
                if opcode & 0x10 != 0 {
                    size |= (read_byte(pos)? as usize) << 0;
                }
                if opcode & 0x20 != 0 {
                    size |= (read_byte(pos)? as usize) << 8;
                }
                if opcode & 0x40 != 0 {
                    size |= (read_byte(pos)? as usize) << 16;
                }

                insns.push(Insn::Copy { offset, size })
            } else {
                let n = opcode as usize;
                let insn = Insn::Insert {
                    data: read_n_bytes(pos, n)?,
                };
                insns.push(insn);
            }
        }

        Ok(insns)
    }

    pub fn read_from_bytes(ref_sha_str: String, bytes: &[u8]) -> Result<Self> {
        let mut delta_pos = bytes;
        let src_buff_len = read_var_len_int(&mut delta_pos, 7)?;
        let tgt_buff_len = read_var_len_int(&mut delta_pos, 7)?;

        let insns = Delta::parse_insns(&mut delta_pos)?;

        Ok(Delta::RefDelta {
            ref_sha_str,
            src_buff_len,
            tgt_buff_len,
            insns,
        })
    }
}

// pos is advanced to the byte after decompressed part
fn decompress_n_bytes(pos: &mut &[u8], n: usize) -> Result<Vec<u8>> {
    let body = *pos;
    let mut decoder = ZlibDecoder::new(body);
    let mut data = Vec::with_capacity(n);
    decoder.read_to_end(&mut data)?;
    *pos = &body[decoder.total_in() as usize..];
    Ok(data)
}

pub(crate) fn build_pack_obj(obj_type: u8, data: &[u8]) -> Result<(String, (u8, Vec<u8>))> {
    // build object file content
    let type_str = match obj_type {
        1 => "commit",
        2 => "tree",
        3 => "blob",
        4 => "tag",
        _ => unreachable!("deltas must be resolved first"),
    };
    let mut store = format!("{} {}\0", type_str, data.len()).into_bytes();
    store.extend_from_slice(&data);

    let sha = sha_encode(&store);
    let sha_str = hex::encode(&sha);

    Ok((sha_str, (obj_type, store)))
}

pub(crate) fn parse_pack_obj(
    pos: &mut &[u8],
    pack_objs: &mut HashMap<String, (u8, Vec<u8>)>,
    deltas: &mut Vec<Delta>,
) -> Result<()> {
    let byte = peek_byte(pos)?;
    let obj_type = (byte >> 4) & 0b111;
    let sz = read_var_len_int(pos, 4)?;

    match obj_type {
        6 => {
            // OFS DELTA
            let mut b = read_byte(pos)?;
            while msb(b) {
                b = read_byte(pos)?;
            }
            unreachable!("obj type is 6, not handled");
        }
        7 => {
            // REF DELTA
            let ref_sha = read_n_bytes(pos, 20)?;
            let ref_sha_str = hex::encode(&ref_sha);

            let delta_data = decompress_n_bytes(pos, sz)?;

            let delta = Delta::read_from_bytes(ref_sha_str, &delta_data)?;
            deltas.push(delta);
        }
        _ => {
            let data = decompress_n_bytes(pos, sz)?;
            let (sha_str, (obj_type, store)) = build_pack_obj(obj_type, &data)?;
            pack_objs.insert(sha_str, (obj_type, store));
        }
    }

    Ok(())
}
