//! The bytes of MIDI that the file format and the ports share: status bytes,
//! the types of a file's meta events, and the channels and keys a message
//! can name.

/// Channels a MIDI message can be on.
pub const CHANNEL_COUNT: usize = 16;
/// Keys a MIDI note can name.
pub const KEY_COUNT: usize = 128;

/// The low half of a channel status byte: its channel (0–15).
pub const CHANNEL_MASK: u8 = 0x0f;
/// The high half of a channel status byte: what the message is.
pub const KIND_MASK: u8 = 0xf0;
/// The seven bits a data byte carries.
pub const DATA_MASK: u8 = 0x7f;
/// The highest value of a data byte: the highest key, the loudest velocity.
pub const MAX_DATA: u8 = DATA_MASK;

/// A key released.
pub const NOTE_OFF: u8 = 0x80;
/// A key pressed; at velocity 0, released.
pub const NOTE_ON: u8 = 0x90;
/// A controller moved.
pub const CONTROL_CHANGE: u8 = 0xb0;
/// A program chosen.
pub const PROGRAM_CHANGE: u8 = 0xc0;
/// The pressure of a whole channel.
pub const CHANNEL_PRESSURE: u8 = 0xd0;
/// A system-exclusive message, in a file `F0 length data`.
pub const SYSEX: u8 = 0xf0;
/// A continued or escaped system-exclusive packet, `F7 length data`.
pub const SYSEX_ESCAPE: u8 = 0xf7;
/// In a file, a meta event: `FF type length data`.
pub const META: u8 = 0xff;

/// Meta event: a text.
pub const META_TEXT: u8 = 0x01;
/// Meta event: the name of a track.
pub const META_TRACK_NAME: u8 = 0x03;
/// Meta event: the end of a track, with no data.
pub const META_END_OF_TRACK: u8 = 0x2f;
/// Meta event: the tempo, in microseconds a quarter note.
pub const META_TEMPO: u8 = 0x51;
/// Meta event: the time signature.
pub const META_TIME_SIGNATURE: u8 = 0x58;

/// The status byte of a message of `kind` on `channel`.
#[must_use]
pub const fn status(kind: u8, channel: u8) -> u8 {
    (kind & KIND_MASK) | (channel & CHANNEL_MASK)
}

/// What the message of channel status byte `status` is ([`NOTE_ON`]...).
#[must_use]
pub const fn kind_of(status: u8) -> u8 {
    status & KIND_MASK
}

/// The channel of channel status byte `status`.
#[must_use]
pub const fn channel_of(status: u8) -> u8 {
    status & CHANNEL_MASK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_byte_holds_its_kind_and_channel() {
        let byte = status(NOTE_ON, 9);
        assert_eq!(byte, 0x99);
        assert_eq!((kind_of(byte), channel_of(byte)), (NOTE_ON, 9));
    }
}
