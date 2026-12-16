//! Phase 1 demo catalogue used to exercise the UI until the local scanner and
//! provider connectors land (Phase 2/3).

#[derive(Debug, Clone)]
pub struct Track {
    pub id: i32,
    pub title: &'static str,
    pub artist: &'static str,
    pub album: &'static str,
    pub source: &'static str,
    pub codec: &'static str,
    pub bit_depth: u8,
    pub sample_rate_hz: u32,
    pub bitrate_kbps: u32,
    pub duration_s: u32,
    pub is_tamil: bool,
}

impl Track {
    pub fn lossless(&self) -> bool {
        matches!(self.codec, "FLAC" | "ALAC" | "WAV")
    }

    pub fn quality_short(&self) -> String {
        if self.lossless() {
            format!(
                "{} {}/{}",
                self.codec,
                self.bit_depth,
                khz(self.sample_rate_hz)
            )
        } else {
            format!("{} {}", self.codec, self.bitrate_kbps)
        }
    }

    pub fn audio_badge(&self, exclusive: bool) -> String {
        let mode = if exclusive {
            "WASAPI Exclusive"
        } else {
            "WASAPI Shared"
        };
        if self.lossless() {
            format!(
                "{} · {}-bit / {} kHz · {}",
                self.codec,
                self.bit_depth,
                khz(self.sample_rate_hz),
                mode
            )
        } else {
            format!(
                "{} · {} kbps · {} kHz · {}",
                self.codec,
                self.bitrate_kbps,
                khz(self.sample_rate_hz),
                mode
            )
        }
    }

    pub fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        [self.title, self.artist, self.album]
            .iter()
            .any(|f| f.to_lowercase().contains(query))
    }
}

pub fn khz(hz: u32) -> String {
    if hz % 1000 == 0 {
        format!("{}", hz / 1000)
    } else {
        format!("{:.1}", hz as f32 / 1000.0)
    }
}

pub fn format_time(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

macro_rules! t {
    ($id:expr, $title:expr, $artist:expr, $album:expr, $src:expr, $codec:expr, $bits:expr, $rate:expr, $kbps:expr, $dur:expr, $ta:expr) => {
        Track {
            id: $id,
            title: $title,
            artist: $artist,
            album: $album,
            source: $src,
            codec: $codec,
            bit_depth: $bits,
            sample_rate_hz: $rate,
            bitrate_kbps: $kbps,
            duration_s: $dur,
            is_tamil: $ta,
        }
    };
}

pub fn demo_tracks() -> Vec<Track> {
    vec![
        t!(
            1,
            "Ilaya Nila",
            "Ilaiyaraaja, S. P. Balasubrahmanyam",
            "Payanangal Mudivathillai",
            "LOCAL",
            "FLAC",
            16,
            44_100,
            0,
            337,
            true
        ),
        t!(
            2,
            "Munbe Vaa",
            "A. R. Rahman, Shreya Ghoshal",
            "Sillunu Oru Kaadhal",
            "LOCAL",
            "FLAC",
            24,
            48_000,
            0,
            360,
            true
        ),
        t!(
            3,
            "Why This Kolaveri Di",
            "Anirudh Ravichander, Dhanush",
            "3",
            "SPOTIFY",
            "OGG",
            0,
            44_100,
            320,
            249,
            true
        ),
        t!(
            4,
            "Kannazhaga",
            "Anirudh Ravichander, Shruti Haasan",
            "3",
            "LOCAL",
            "FLAC",
            24,
            96_000,
            0,
            233,
            true
        ),
        t!(
            5,
            "கண்ணான கண்ணே",
            "D. Imman, Sid Sriram",
            "Viswasam",
            "GAANA",
            "AAC",
            0,
            44_100,
            256,
            263,
            true
        ),
        t!(
            6,
            "Rowdy Baby",
            "Yuvan Shankar Raja, Dhanush, Dhee",
            "Maari 2",
            "YOUTUBE",
            "OPUS",
            0,
            48_000,
            160,
            285,
            true
        ),
        t!(
            7,
            "Ennodu Nee Irundhaal",
            "A. R. Rahman, Sid Sriram",
            "I",
            "APPLE",
            "ALAC",
            24,
            48_000,
            0,
            351,
            true
        ),
        t!(
            8,
            "Nenjukkul Peidhidum",
            "Harris Jayaraj, Hariharan",
            "Vaaranam Aayiram",
            "LOCAL",
            "FLAC",
            16,
            44_100,
            0,
            310,
            true
        ),
        t!(
            9,
            "Kaattu Payale",
            "G. V. Prakash, Dhee",
            "Soorarai Pottru",
            "SPOTIFY",
            "OGG",
            0,
            44_100,
            320,
            222,
            true
        ),
        t!(
            10,
            "Katchi Sera",
            "Sai Abhyankkar",
            "Katchi Sera (Single)",
            "YOUTUBE",
            "OPUS",
            0,
            48_000,
            160,
            204,
            true
        ),
        t!(
            11,
            "Malare",
            "Rajesh Murugesan, Vijay Yesudas",
            "Premam",
            "LOCAL",
            "MP3",
            0,
            44_100,
            320,
            302,
            false
        ),
        t!(
            12,
            "Nee Partha Vizhigal",
            "Anirudh Ravichander, Vijay Yesudas",
            "3",
            "LOCAL",
            "FLAC",
            16,
            44_100,
            0,
            296,
            true
        ),
        t!(
            13,
            "Poo Nee Poo",
            "Santhosh Narayanan, Pradeep Kumar",
            "Kaala",
            "GAANA",
            "AAC",
            0,
            44_100,
            256,
            255,
            true
        ),
        t!(
            14,
            "Blinding Lights",
            "The Weeknd",
            "After Hours",
            "SPOTIFY",
            "OGG",
            0,
            44_100,
            320,
            200,
            false
        ),
        t!(
            15,
            "Tum Hi Ho",
            "Mithoon, Arijit Singh",
            "Aashiqui 2",
            "APPLE",
            "ALAC",
            16,
            44_100,
            0,
            262,
            false
        ),
        t!(
            16,
            "Hotel California",
            "Eagles",
            "Hotel California",
            "LOCAL",
            "FLAC",
            24,
            192_000,
            0,
            391,
            false
        ),
        t!(
            17,
            "Kun Faya Kun",
            "A. R. Rahman, Javed Ali, Mohit Chauhan",
            "Rockstar",
            "LOCAL",
            "FLAC",
            16,
            44_100,
            0,
            473,
            false
        ),
        t!(
            18,
            "Vaathi Coming",
            "Anirudh Ravichander",
            "Master",
            "YOUTUBE",
            "OPUS",
            0,
            48_000,
            160,
            228,
            true
        ),
        t!(
            19,
            "Thalli Pogathey",
            "A. R. Rahman, Sid Sriram",
            "Achcham Yenbadhu Madamaiyada",
            "LOCAL",
            "FLAC",
            24,
            48_000,
            0,
            342,
            true
        ),
        t!(
            20,
            "Levitating",
            "Dua Lipa",
            "Future Nostalgia",
            "SPOTIFY",
            "OGG",
            0,
            44_100,
            320,
            203,
            false
        ),
        t!(
            21,
            "Ninaivo Oru Paravai",
            "Ilaiyaraaja, Kamal Haasan, S. Janaki",
            "Sigappu Rojakkal",
            "LOCAL",
            "WAV",
            16,
            44_100,
            0,
            278,
            true
        ),
        t!(
            22,
            "Uyire Uyire",
            "A. R. Rahman, Hariharan, K. S. Chithra",
            "Bombay",
            "APPLE",
            "ALAC",
            16,
            44_100,
            0,
            410,
            true
        ),
        t!(
            23,
            "Clair de Lune",
            "Claude Debussy",
            "Suite bergamasque",
            "LOCAL",
            "FLAC",
            24,
            96_000,
            0,
            302,
            false
        ),
        t!(
            24,
            "நீ கவிதைகளா",
            "Vidyasagar",
            "Maragatha Naanayam",
            "GAANA",
            "AAC",
            0,
            44_100,
            256,
            245,
            true
        ),
    ]
}
