//! `adapters-dmx-artnet` – Art-Net input over UDP (#1213): one venue-patch device listens for ArtDmx on one
//! configured universe and forwards each frame as `DeviceMsg::Dmx` from channel 1. The universe is device routing,
//! never part of the rig address.
//!
//! Input only: output through Art-Net is a different device unit. The reader is one tokio task awaiting `recv_from`;
//! a full bridge channel drops the frame, never blocks the socket.

use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;

use adapters_core::{Adapter, Direction, Inbound, PortInfo};
use anyhow::{anyhow, Context};
use protocol::artnet::{parse_artdmx, MAX_UNIVERSE};
use protocol::{DeviceMsg, DmxMessage};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Art-Net's standard UDP port. The venue patch still names its listener explicitly.
pub const STANDARD_PORT: u16 = 6454;
/// The largest UDP datagram we accept. ArtDmx needs at most 530 bytes; larger trailing bytes are ignored by the parser.
const MAX_DATAGRAM: usize = 65_507;

/// One Art-Net input device of the venue patch.
pub struct DmxArtNetAdapter {
    outlet: String,
    listen: SocketAddr,
    universe: u16,
    socket: Option<Arc<UdpSocket>>,
    reader: Option<JoinHandle<()>>,
}

impl DmxArtNetAdapter {
    /// `listen` is the UDP socket address; `universe` is the Art-Net port-address this device routes.
    pub fn new(outlet: impl Into<String>, listen: &str, universe: u16) -> anyhow::Result<Self> {
        if universe > MAX_UNIVERSE {
            return Err(anyhow!(
                "dmx-artnet universe {universe} is outside 0..={MAX_UNIVERSE}"
            ));
        }
        let listen = listen
            .to_socket_addrs()
            .with_context(|| format!("dmx-artnet listen {listen:?}"))?
            .next()
            .ok_or_else(|| anyhow!("dmx-artnet listen {listen:?} resolves to nothing"))?;
        Ok(DmxArtNetAdapter {
            outlet: outlet.into(),
            listen,
            universe,
            socket: None,
            reader: None,
        })
    }

    /// The address the socket is bound to (after `start`; port 0 in `listen` picks a free one).
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.socket.as_ref().and_then(|s| s.local_addr().ok())
    }
}

impl Adapter for DmxArtNetAdapter {
    fn name(&self) -> &'static str {
        "dmx-artnet"
    }

    /// Needs a tokio runtime (the bridge's): binds the socket and spawns the reader task.
    fn start(&mut self, inbound: mpsc::Sender<Inbound>) -> anyhow::Result<()> {
        let std_socket = std::net::UdpSocket::bind(self.listen)
            .with_context(|| format!("dmx-artnet bind {}", self.listen))?;
        std_socket.set_nonblocking(true)?;
        let socket =
            Arc::new(UdpSocket::from_std(std_socket).context("dmx-artnet socket into tokio")?);
        let reader_socket = socket.clone();
        let outlet = self.outlet.clone();
        let universe = self.universe;
        self.reader = Some(tokio::spawn(async move {
            let mut buf = vec![0u8; MAX_DATAGRAM];
            loop {
                let Ok((n, _peer)) = reader_socket.recv_from(&mut buf).await else {
                    break;
                };
                match parse_artdmx(&buf[..n]) {
                    Ok(frame) if frame.universe == universe => {
                        let msg = DeviceMsg::Dmx(DmxMessage {
                            ch: 1,
                            values: frame.channels.to_vec(),
                            fade: None,
                        });
                        if inbound
                            .try_send(Inbound {
                                outlet: outlet.clone(),
                                msg,
                            })
                            .is_err()
                        {
                            tracing::warn!(
                                outlet,
                                universe,
                                "Art-Net in dropped: bridge channel full"
                            );
                        }
                    }
                    Ok(_) => {}
                    Err(e) => tracing::debug!(outlet, universe, "Art-Net in ignored: {e}"),
                }
            }
        }));
        self.socket = Some(socket);
        Ok(())
    }

    fn send(&mut self, _msg: &DeviceMsg) -> anyhow::Result<()> {
        Err(anyhow!("dmx-artnet {:?} is input only", self.outlet))
    }

    fn stop(&mut self) -> anyhow::Result<()> {
        if let Some(reader) = self.reader.take() {
            reader.abort();
        }
        self.socket = None;
        Ok(())
    }

    /// There is nothing to discover: the patched listener and universe are the port this input device can see.
    fn ports(&self) -> Vec<PortInfo> {
        vec![PortInfo {
            name: format!("{} universe {}", self.listen, self.universe),
            direction: Direction::In,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::artnet::{ID, MIN_PROTOCOL_VERSION, OP_DMX};
    use std::time::Duration;

    fn packet(universe: u16, channels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&ID);
        out.extend_from_slice(&OP_DMX.to_le_bytes());
        out.extend_from_slice(&MIN_PROTOCOL_VERSION.to_be_bytes());
        out.extend_from_slice(&[0, 0]);
        out.push((universe & 0xff) as u8);
        out.push((universe >> 8) as u8);
        out.extend_from_slice(&(channels.len() as u16).to_be_bytes());
        out.extend_from_slice(channels);
        out
    }

    #[test]
    fn refuses_an_impossible_universe() {
        assert!(DmxArtNetAdapter::new("lights", "127.0.0.1:0", MAX_UNIVERSE + 1).is_err());
        assert!(DmxArtNetAdapter::new("lights", "127.0.0.1:0", 0).is_ok());
    }

    /// A loopback ArtDmx frame of the patched universe arrives as one DMX input range; another universe is ignored.
    #[tokio::test]
    async fn udp_in_filters_the_patched_universe() {
        let peer = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let mut adapter = DmxArtNetAdapter::new("lights", "127.0.0.1:0", 3).unwrap();
        let (tx, mut rx) = mpsc::channel(8);
        adapter.start(tx).unwrap();
        let listen = adapter.local_addr().unwrap();
        assert!(listen.ip().is_loopback());
        assert_ne!(listen.port(), 0);
        assert_eq!(adapter.ports().len(), 1);
        assert!(adapter.ports()[0].name.contains("universe 3"));

        peer.send_to(&packet(2, &[1, 2]), listen).await.unwrap();
        peer.send_to(&packet(3, &[10, 20, 30, 40]), listen)
            .await
            .unwrap();
        let inbound = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(inbound.outlet, "lights");
        assert_eq!(
            inbound.msg,
            DeviceMsg::Dmx(DmxMessage {
                ch: 1,
                values: vec![10, 20, 30, 40],
                fade: None
            })
        );

        assert!(adapter.send(&inbound.msg).is_err(), "input only");
        adapter.stop().unwrap();
        assert!(adapter.local_addr().is_none(), "stop closes the listener");
    }
}
