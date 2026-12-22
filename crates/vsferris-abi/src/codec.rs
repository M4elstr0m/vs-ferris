/// Appends values in the wire format: little endian, strings prefixed by their byte length.
#[derive(Default)]
pub struct Writer(Vec<u8>);

macro_rules! numbers {
    ($($write:ident, $read:ident: $ty:ty);+ $(;)?) => {
        impl Writer {
            $(
                #[doc = concat!("Appends a `", stringify!($ty), "`.")]
                pub fn $write(mut self, value: $ty) -> Self {
                    self.0.extend_from_slice(&value.to_le_bytes());
                    self
                }
            )+
        }

        impl Reader<'_> {
            $(
                #[doc = concat!("Takes a `", stringify!($ty), "`, or zero if the data ended.")]
                pub fn $read(&mut self) -> $ty {
                    <$ty>::from_le_bytes(self.array())
                }
            )+
        }
    };
}

numbers! {
    u8, read_u8: u8;
    i32, read_i32: i32;
    u32, read_u32: u32;
    i64, read_i64: i64;
    f32, read_f32: f32;
    f64, read_f64: f64;
}

impl Writer {
    /// An empty buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a boolean as one byte.
    pub fn bool(self, value: bool) -> Self {
        self.u8(value.into())
    }

    /// Appends a length-prefixed UTF-8 string.
    pub fn str(self, value: &str) -> Self {
        let mut this = self.u32(value.len() as u32);
        this.0.extend_from_slice(value.as_bytes());
        this
    }

    /// The bytes written so far.
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

/// Takes values back out of a buffer written by [`Writer`] or by the C# host.
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    /// Reads from the start of `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// Whether every byte has been consumed.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn take(&mut self, count: usize) -> &'a [u8] {
        let (head, tail) = self.0.split_at(count.min(self.0.len()));
        self.0 = tail;
        head
    }

    fn array<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0; N];
        let bytes = self.take(N);
        out[..bytes.len()].copy_from_slice(bytes);
        out
    }

    /// Takes a boolean.
    pub fn read_bool(&mut self) -> bool {
        self.read_u8() != 0
    }

    /// Takes a length-prefixed string.
    pub fn read_string(&mut self) -> String {
        let length = self.read_u32() as usize;
        String::from_utf8_lossy(self.take(length)).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip() {
        let bytes = Writer::new()
            .bool(true)
            .i64(-5)
            .str("épée")
            .f64(1.5)
            .into_bytes();
        let mut reader = Reader::new(&bytes);
        assert!(reader.read_bool());
        assert_eq!(reader.read_i64(), -5);
        assert_eq!(reader.read_string(), "épée");
        assert_eq!(reader.read_f64(), 1.5);
        assert!(reader.is_empty());
    }

    #[test]
    fn truncated_data_reads_as_empty_values() {
        let mut reader = Reader::new(&[9, 0, 0, 0, b'a']);
        assert_eq!(reader.read_string(), "a");
        assert_eq!(reader.read_i32(), 0);
    }
}
