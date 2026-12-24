use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

const HANDSHAKE: &[u8] = b"JDWP-Handshake";
const FLAG_REPLY: u8 = 0x80;

pub const EVENT_SINGLE_STEP: u8 = 1;
pub const EVENT_BREAKPOINT: u8 = 2;
pub const EVENT_CLASS_PREPARE: u8 = 8;
pub const EVENT_VM_START: u8 = 90;
pub const EVENT_VM_DEATH: u8 = 99;

pub const STEP_SIZE_LINE: u32 = 1;
pub const STEP_DEPTH_INTO: u32 = 0;
pub const STEP_DEPTH_OVER: u32 = 1;
pub const STEP_DEPTH_OUT: u32 = 2;

#[derive(Debug, Clone, Copy)]
pub struct IdSizes {
    pub field: usize,
    pub method: usize,
    pub object: usize,
    pub ref_type: usize,
    pub frame: usize,
}

impl Default for IdSizes {
    fn default() -> Self {
        Self {
            field: 8,
            method: 8,
            object: 8,
            ref_type: 8,
            frame: 8,
        }
    }
}

#[derive(Debug, Clone)]
pub struct JdwpReply {
    pub error_code: u16,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct JdwpLocation {
    pub type_tag: u8,
    pub class_id: u64,
    pub method_id: u64,
    pub index: u64,
}

#[derive(Debug, Clone)]
pub struct JdwpClassInfo {
    pub ref_type_tag: u8,
    pub type_id: u64,
    pub signature: String,
    pub status: u32,
}

#[derive(Debug, Clone)]
pub struct JdwpMethodInfo {
    pub method_id: u64,
    pub name: String,
    pub signature: String,
    pub mod_bits: u32,
}

#[derive(Debug, Clone)]
pub struct JdwpFieldInfo {
    pub field_id: u64,
    pub name: String,
    pub signature: String,
    pub mod_bits: u32,
}

#[derive(Debug, Clone)]
pub struct LineCodeEntry {
    pub code_index: u64,
    pub line_number: i32,
}

#[derive(Debug, Clone)]
pub struct LocalVarSlot {
    pub code_index: u64,
    pub name: String,
    pub signature: String,
    pub length: u32,
    pub slot: u32,
}

#[derive(Debug, Clone)]
pub struct JdwpFrameInfo {
    pub frame_id: u64,
    pub location: JdwpLocation,
}

#[derive(Debug, Clone)]
pub enum JdwpEvent {
    VmStart {
        thread_id: u64,
    },
    SingleStep {
        request_id: u32,
        thread_id: u64,
        location: JdwpLocation,
    },
    Breakpoint {
        request_id: u32,
        thread_id: u64,
        location: JdwpLocation,
    },
    ClassPrepare {
        request_id: u32,
        thread_id: u64,
        ref_type_tag: u8,
        type_id: u64,
        signature: String,
    },
    VmDeath,
    VmDisconnect,
}

#[derive(Debug, Clone)]
pub struct JdwpEventBatch {
    pub suspend_policy: u8,
    pub events: Vec<JdwpEvent>,
}

#[derive(Debug, Clone)]
pub enum RawValue {
    Byte(i8),
    Char(u16),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Boolean(bool),
    Void,
    String(u64),
    Object(u64),
    Array(u64),
    Thread(u64),
    ClassObject(u64),
    Other(u8, u64),
}

pub struct PacketWriter {
    buf: Vec<u8>,
}

impl PacketWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_id(&mut self, id: u64, size: usize) {
        let bytes = id.to_be_bytes();
        let start = 8usize.saturating_sub(size);
        self.buf.extend_from_slice(&bytes[start..]);
    }

    pub fn write_string(&mut self, s: &str) {
        let bytes = s.as_bytes();
        self.write_u32(bytes.len() as u32);
        self.buf.extend_from_slice(bytes);
    }

    pub fn write_location(&mut self, loc: &JdwpLocation, sizes: &IdSizes) {
        self.write_u8(loc.type_tag);
        self.write_id(loc.class_id, sizes.ref_type);
        self.write_id(loc.method_id, sizes.method);
        self.write_u64(loc.index);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

pub struct PacketReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> PacketReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn read_u8(&mut self) -> io::Result<u8> {
        if self.pos >= self.data.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "eof u8"));
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    pub fn read_i8(&mut self) -> io::Result<i8> {
        Ok(self.read_u8()? as i8)
    }

    pub fn read_u16(&mut self) -> io::Result<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_i16(&mut self) -> io::Result<i16> {
        let bytes = self.take(2)?;
        Ok(i16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_u32(&mut self) -> io::Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_i32(&mut self) -> io::Result<i32> {
        let bytes = self.take(4)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_u64(&mut self) -> io::Result<u64> {
        let bytes = self.take(8)?;
        Ok(u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    pub fn read_i64(&mut self) -> io::Result<i64> {
        let bytes = self.take(8)?;
        Ok(i64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    pub fn read_f32(&mut self) -> io::Result<f32> {
        let bytes = self.take(4)?;
        Ok(f32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_f64(&mut self) -> io::Result<f64> {
        let bytes = self.take(8)?;
        Ok(f64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    pub fn read_id(&mut self, size: usize) -> io::Result<u64> {
        let bytes = self.take(size)?;
        let mut out = [0u8; 8];
        let start = 8usize.saturating_sub(size);
        out[start..].copy_from_slice(bytes);
        Ok(u64::from_be_bytes(out))
    }

    pub fn read_string(&mut self) -> io::Result<String> {
        let len = self.read_u32()? as usize;
        let bytes = self.take(len)?;
        Ok(String::from_utf8_lossy(bytes).to_string())
    }

    pub fn read_location(&mut self, sizes: &IdSizes) -> io::Result<JdwpLocation> {
        Ok(JdwpLocation {
            type_tag: self.read_u8()?,
            class_id: self.read_id(sizes.ref_type)?,
            method_id: self.read_id(sizes.method)?,
            index: self.read_u64()?,
        })
    }

    pub fn read_tagged_value(&mut self, sizes: &IdSizes) -> io::Result<RawValue> {
        let tag = self.read_u8()?;
        let val = match tag {
            b'B' => RawValue::Byte(self.read_i8()?),
            b'C' => RawValue::Char(self.read_u16()?),
            b'S' => RawValue::Short(self.read_i16()?),
            b'I' => RawValue::Int(self.read_i32()?),
            b'J' => RawValue::Long(self.read_i64()?),
            b'F' => RawValue::Float(self.read_f32()?),
            b'D' => RawValue::Double(self.read_f64()?),
            b'Z' => RawValue::Boolean(self.read_u8()? != 0),
            b'V' => RawValue::Void,
            b's' => RawValue::String(self.read_id(sizes.object)?),
            b'L' => RawValue::Object(self.read_id(sizes.object)?),
            b'[' => RawValue::Array(self.read_id(sizes.object)?),
            b't' => RawValue::Thread(self.read_id(sizes.object)?),
            b'c' => RawValue::ClassObject(self.read_id(sizes.object)?),
            other => RawValue::Other(other, self.read_id(sizes.object)?),
        };
        Ok(val)
    }

    fn take(&mut self, len: usize) -> io::Result<&'a [u8]> {
        if self.pos + len > self.data.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "packet buffer underflow",
            ));
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }
}

fn parse_event_composite(data: &[u8], sizes: &IdSizes) -> io::Result<JdwpEventBatch> {
    let mut r = PacketReader::new(data);
    let suspend_policy = r.read_u8()?;
    let count = r.read_u32()?;
    let mut events = Vec::with_capacity(count as usize);

    for _ in 0..count {
        let kind = r.read_u8()?;
        match kind {
            EVENT_SINGLE_STEP => {
                let request_id = r.read_u32()?;
                let thread_id = r.read_id(sizes.object)?;
                let location = r.read_location(sizes)?;
                events.push(JdwpEvent::SingleStep {
                    request_id,
                    thread_id,
                    location,
                });
            }
            EVENT_BREAKPOINT => {
                let request_id = r.read_u32()?;
                let thread_id = r.read_id(sizes.object)?;
                let location = r.read_location(sizes)?;
                events.push(JdwpEvent::Breakpoint {
                    request_id,
                    thread_id,
                    location,
                });
            }
            EVENT_CLASS_PREPARE => {
                let request_id = r.read_u32()?;
                let thread_id = r.read_id(sizes.object)?;
                let ref_type_tag = r.read_u8()?;
                let type_id = r.read_id(sizes.ref_type)?;
                let signature = r.read_string()?;
                let _status = r.read_u32()?;
                events.push(JdwpEvent::ClassPrepare {
                    request_id,
                    thread_id,
                    ref_type_tag,
                    type_id,
                    signature,
                });
            }
            EVENT_VM_START => {
                let _request_id = r.read_u32()?;
                let thread_id = r.read_id(sizes.object)?;
                events.push(JdwpEvent::VmStart { thread_id });
            }
            EVENT_VM_DEATH => {
                let _request_id = r.read_u32()?;
                events.push(JdwpEvent::VmDeath);
            }
            _ => {
                // Unknown event kinds stop parsing remaining composite payload cleanly
                break;
            }
        }
    }

    Ok(JdwpEventBatch {
        suspend_policy,
        events,
    })
}

pub struct JdwpClient {
    writer: Mutex<TcpStream>,
    pending: Arc<Mutex<HashMap<u32, mpsc::SyncSender<JdwpReply>>>>,
    next_id: AtomicU32,
    pub id_sizes: IdSizes,
}

impl JdwpClient {
    pub fn connect(addr: &str) -> io::Result<(Arc<Self>, mpsc::Receiver<JdwpEventBatch>)> {
        let mut stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;

        stream.write_all(HANDSHAKE)?;
        stream.flush()?;
        let mut hs_buf = [0u8; HANDSHAKE.len()];
        stream.read_exact(&mut hs_buf)?;
        if &hs_buf != HANDSHAKE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid JDWP handshake response",
            ));
        }

        // Remove read timeout for long-running event listener thread
        stream.set_read_timeout(None)?;

        let mut reader_stream = stream.try_clone()?;
        let pending: Arc<Mutex<HashMap<u32, mpsc::SyncSender<JdwpReply>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (event_tx, event_rx) = mpsc::channel::<JdwpEventBatch>();
        let sizes_slot = Arc::new(Mutex::new(IdSizes::default()));

        let pending_bg = Arc::clone(&pending);
        let sizes_bg = Arc::clone(&sizes_slot);
        thread::spawn(move || {
            let mut header = [0u8; 11];
            loop {
                if reader_stream.read_exact(&mut header).is_err() {
                    let _ = event_tx.send(JdwpEventBatch {
                        suspend_policy: 0,
                        events: vec![JdwpEvent::VmDisconnect],
                    });
                    break;
                }
                let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
                let id = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
                let flags = header[8];
                if length < 11 {
                    continue;
                }
                let body_len = length - 11;
                let mut body = vec![0u8; body_len];
                if body_len > 0 && reader_stream.read_exact(&mut body).is_err() {
                    let _ = event_tx.send(JdwpEventBatch {
                        suspend_policy: 0,
                        events: vec![JdwpEvent::VmDisconnect],
                    });
                    break;
                }

                if flags & FLAG_REPLY != 0 {
                    let error_code = u16::from_be_bytes([header[9], header[10]]);
                    let tx = pending_bg.lock().ok().and_then(|mut m| m.remove(&id));
                    if let Some(sender) = tx {
                        let _ = sender.try_send(JdwpReply {
                            error_code,
                            data: body,
                        });
                    }
                } else {
                    let cmd_set = header[9];
                    let cmd = header[10];
                    if cmd_set == 64 && cmd == 100 {
                        let sizes = sizes_bg.lock().map(|g| *g).unwrap_or_default();
                        if let Ok(batch) = parse_event_composite(&body, &sizes) {
                            let _ = event_tx.send(batch);
                        }
                    }
                }
            }
        });

        let mut client = Self {
            writer: Mutex::new(stream),
            pending,
            next_id: AtomicU32::new(1),
            id_sizes: IdSizes::default(),
        };

        // Query real VM ID sizes immediately
        let reply = client.send_command(1, 7, &[])?;
        let mut r = PacketReader::new(&reply.data);
        let sizes = IdSizes {
            field: r.read_i32()? as usize,
            method: r.read_i32()? as usize,
            object: r.read_i32()? as usize,
            ref_type: r.read_i32()? as usize,
            frame: r.read_i32()? as usize,
        };
        if let Ok(mut guard) = sizes_slot.lock() {
            *guard = sizes;
        }
        client.id_sizes = sizes;

        Ok((Arc::new(client), event_rx))
    }

    pub fn send_command(&self, cmd_set: u8, cmd: u8, body: &[u8]) -> io::Result<JdwpReply> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::sync_channel(1);
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(id, tx);
        }

        let length = (11 + body.len()) as u32;
        let mut packet = Vec::with_capacity(length as usize);
        packet.extend_from_slice(&length.to_be_bytes());
        packet.extend_from_slice(&id.to_be_bytes());
        packet.push(0); // command packet
        packet.push(cmd_set);
        packet.push(cmd);
        packet.extend_from_slice(body);

        {
            let mut stream = self
                .writer
                .lock()
                .map_err(|_| io::Error::new(io::ErrorKind::Other, "jdwp writer lock poisoned"))?;
            if let Err(err) = stream.write_all(&packet).and_then(|_| stream.flush()) {
                if let Ok(mut pending) = self.pending.lock() {
                    pending.remove(&id);
                }
                return Err(err);
            }
        }

        match rx.recv_timeout(Duration::from_secs(8)) {
            Ok(reply) => {
                if reply.error_code != 0 {
                    Err(io::Error::new(
                        io::ErrorKind::Other,
                        format!("JDWP error {} on ({cmd_set},{cmd})", reply.error_code),
                    ))
                } else {
                    Ok(reply)
                }
            }
            Err(_) => {
                if let Ok(mut pending) = self.pending.lock() {
                    pending.remove(&id);
                }
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("JDWP timeout on ({cmd_set},{cmd})"),
                ))
            }
        }
    }

    pub fn resume_vm(&self) -> io::Result<()> {
        let _ = self.send_command(1, 9, &[])?;
        Ok(())
    }

    pub fn suspend_vm(&self) -> io::Result<()> {
        let _ = self.send_command(1, 8, &[])?;
        Ok(())
    }

    pub fn exit_vm(&self, code: i32) -> io::Result<()> {
        let mut w = PacketWriter::new();
        w.write_i32(code);
        let _ = self.send_command(1, 10, &w.into_bytes());
        Ok(())
    }

    pub fn all_classes(&self) -> io::Result<Vec<JdwpClassInfo>> {
        let reply = self.send_command(1, 3, &[])?;
        let mut r = PacketReader::new(&reply.data);
        let count = r.read_u32()? as usize;
        let mut classes = Vec::with_capacity(count);
        for _ in 0..count {
            classes.push(JdwpClassInfo {
                ref_type_tag: r.read_u8()?,
                type_id: r.read_id(self.id_sizes.ref_type)?,
                signature: r.read_string()?,
                status: r.read_u32()?,
            });
        }
        Ok(classes)
    }

    pub fn class_signature(&self, ref_type_id: u64) -> io::Result<String> {
        let mut w = PacketWriter::new();
        w.write_id(ref_type_id, self.id_sizes.ref_type);
        let reply = self.send_command(2, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_string()
    }

    pub fn class_source_file(&self, ref_type_id: u64) -> io::Result<String> {
        let mut w = PacketWriter::new();
        w.write_id(ref_type_id, self.id_sizes.ref_type);
        let reply = self.send_command(2, 7, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_string()
    }

    pub fn class_methods(&self, ref_type_id: u64) -> io::Result<Vec<JdwpMethodInfo>> {
        let mut w = PacketWriter::new();
        w.write_id(ref_type_id, self.id_sizes.ref_type);
        let reply = self.send_command(2, 5, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let count = r.read_u32()? as usize;
        let mut methods = Vec::with_capacity(count);
        for _ in 0..count {
            methods.push(JdwpMethodInfo {
                method_id: r.read_id(self.id_sizes.method)?,
                name: r.read_string()?,
                signature: r.read_string()?,
                mod_bits: r.read_u32()?,
            });
        }
        Ok(methods)
    }

    pub fn class_fields(&self, ref_type_id: u64) -> io::Result<Vec<JdwpFieldInfo>> {
        let mut w = PacketWriter::new();
        w.write_id(ref_type_id, self.id_sizes.ref_type);
        let reply = self.send_command(2, 4, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let count = r.read_u32()? as usize;
        let mut fields = Vec::with_capacity(count);
        for _ in 0..count {
            fields.push(JdwpFieldInfo {
                field_id: r.read_id(self.id_sizes.field)?,
                name: r.read_string()?,
                signature: r.read_string()?,
                mod_bits: r.read_u32()?,
            });
        }
        Ok(fields)
    }

    pub fn method_line_table(
        &self,
        ref_type_id: u64,
        method_id: u64,
    ) -> io::Result<Vec<LineCodeEntry>> {
        let mut w = PacketWriter::new();
        w.write_id(ref_type_id, self.id_sizes.ref_type);
        w.write_id(method_id, self.id_sizes.method);
        let reply = self.send_command(6, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let _start = r.read_i64()?;
        let _end = r.read_i64()?;
        let count = r.read_u32()? as usize;
        let mut lines = Vec::with_capacity(count);
        for _ in 0..count {
            lines.push(LineCodeEntry {
                code_index: r.read_u64()?,
                line_number: r.read_i32()?,
            });
        }
        Ok(lines)
    }

    pub fn method_variable_table(
        &self,
        ref_type_id: u64,
        method_id: u64,
    ) -> io::Result<Vec<LocalVarSlot>> {
        let mut w = PacketWriter::new();
        w.write_id(ref_type_id, self.id_sizes.ref_type);
        w.write_id(method_id, self.id_sizes.method);
        let reply = self.send_command(6, 2, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let _arg_cnt = r.read_i32()?;
        let count = r.read_u32()? as usize;
        let mut vars = Vec::with_capacity(count);
        for _ in 0..count {
            vars.push(LocalVarSlot {
                code_index: r.read_u64()?,
                name: r.read_string()?,
                signature: r.read_string()?,
                length: r.read_u32()?,
                slot: r.read_u32()?,
            });
        }
        Ok(vars)
    }

    pub fn thread_frames(&self, thread_id: u64, start: i32, len: i32) -> io::Result<Vec<JdwpFrameInfo>> {
        let mut w = PacketWriter::new();
        w.write_id(thread_id, self.id_sizes.object);
        w.write_i32(start);
        w.write_i32(len);
        let reply = self.send_command(11, 6, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let count = r.read_i32()? as usize;
        let mut frames = Vec::with_capacity(count);
        for _ in 0..count {
            frames.push(JdwpFrameInfo {
                frame_id: r.read_id(self.id_sizes.frame)?,
                location: r.read_location(&self.id_sizes)?,
            });
        }
        Ok(frames)
    }

    pub fn frame_get_values(
        &self,
        thread_id: u64,
        frame_id: u64,
        slots: &[(u32, u8)],
    ) -> io::Result<Vec<RawValue>> {
        let mut w = PacketWriter::new();
        w.write_id(thread_id, self.id_sizes.object);
        w.write_id(frame_id, self.id_sizes.frame);
        w.write_u32(slots.len() as u32);
        for (slot, sig_byte) in slots {
            w.write_u32(*slot);
            w.write_u8(*sig_byte);
        }
        let reply = self.send_command(16, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let count = r.read_u32()? as usize;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(r.read_tagged_value(&self.id_sizes)?);
        }
        Ok(values)
    }

    pub fn string_value(&self, object_id: u64) -> io::Result<String> {
        let mut w = PacketWriter::new();
        w.write_id(object_id, self.id_sizes.object);
        let reply = self.send_command(10, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_string()
    }

    pub fn object_ref_type(&self, object_id: u64) -> io::Result<(u8, u64)> {
        let mut w = PacketWriter::new();
        w.write_id(object_id, self.id_sizes.object);
        let reply = self.send_command(9, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        Ok((r.read_u8()?, r.read_id(self.id_sizes.ref_type)?))
    }

    pub fn object_get_values(&self, object_id: u64, field_ids: &[u64]) -> io::Result<Vec<RawValue>> {
        let mut w = PacketWriter::new();
        w.write_id(object_id, self.id_sizes.object);
        w.write_u32(field_ids.len() as u32);
        for fid in field_ids {
            w.write_id(*fid, self.id_sizes.field);
        }
        let reply = self.send_command(9, 2, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        let count = r.read_u32()? as usize;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(r.read_tagged_value(&self.id_sizes)?);
        }
        Ok(values)
    }

    pub fn array_length(&self, array_id: u64) -> io::Result<i32> {
        let mut w = PacketWriter::new();
        w.write_id(array_id, self.id_sizes.object);
        let reply = self.send_command(13, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_i32()
    }

    pub fn set_class_prepare_request(&self, excludes: &[&str]) -> io::Result<u32> {
        let mut w = PacketWriter::new();
        w.write_u8(EVENT_CLASS_PREPARE);
        w.write_u8(2); // suspend all
        w.write_u32(excludes.len() as u32);
        for pat in excludes {
            w.write_u8(6); // ClassExclude
            w.write_string(pat);
        }
        let reply = self.send_command(15, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_u32()
    }

    pub fn set_breakpoint(&self, loc: &JdwpLocation) -> io::Result<u32> {
        let mut w = PacketWriter::new();
        w.write_u8(EVENT_BREAKPOINT);
        w.write_u8(2); // suspend all
        w.write_u32(1); // 1 modifier
        w.write_u8(7); // LocationOnly
        w.write_location(loc, &self.id_sizes);
        let reply = self.send_command(15, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_u32()
    }

    pub fn set_step_request(&self, thread_id: u64, depth: u32) -> io::Result<u32> {
        let mut w = PacketWriter::new();
        w.write_u8(EVENT_SINGLE_STEP);
        w.write_u8(2); // suspend all
        w.write_u32(1); // 1 modifier
        w.write_u8(10); // Step
        w.write_id(thread_id, self.id_sizes.object);
        w.write_u32(STEP_SIZE_LINE);
        w.write_u32(depth);
        let reply = self.send_command(15, 1, &w.into_bytes())?;
        let mut r = PacketReader::new(&reply.data);
        r.read_u32()
    }

    pub fn clear_event_request(&self, event_kind: u8, request_id: u32) -> io::Result<()> {
        let mut w = PacketWriter::new();
        w.write_u8(event_kind);
        w.write_u32(request_id);
        let _ = self.send_command(15, 2, &w.into_bytes())?;
        Ok(())
    }
}
