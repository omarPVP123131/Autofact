//! Closed, bounded machine settings. No generic UI/ABI command can cross the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Setting {
    Direction = 1,
    Filter = 2,
    SmelterMode = 3,
    Recipe = 4,
    UndergroundExit = 5,
    Enabled = 6,
}
impl Setting {
    pub fn from_wire(n: u8) -> Result<Self, String> {
        match n {
            1 => Ok(Self::Direction),
            2 => Ok(Self::Filter),
            3 => Ok(Self::SmelterMode),
            4 => Ok(Self::Recipe),
            5 => Ok(Self::UndergroundExit),
            6 => Ok(Self::Enabled),
            _ => Err("Ajuste LAN desconocido".into()),
        }
    }
    pub fn valid(self, n: u8) -> bool {
        n <= match self {
            Self::Direction => 3,
            Self::Filter => 9, // 0 = any, 1..9 = core item index + 1
            Self::SmelterMode | Self::Recipe => 2,
            Self::UndergroundExit | Self::Enabled => 1,
        }
    }
}
