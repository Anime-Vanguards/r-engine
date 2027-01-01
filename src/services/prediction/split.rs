//! Split links have no peer engine to read during a step. Exchange subscriptions
//! and scripted inputs before the server starts, then take all dated samples
//! at the end of the frame. Only owned values cross the server thread boundary.

use super::*;
use crate::loopback::{Bridge, sendable::{SStr, SValue}};
use r_engine_guiserv::FixedPacket;

// Match the shared link's Studio ordering: a second step in this frame can
// already consume an input fired by the first. Ordinary split pairs stay parallel.
pub(crate) fn client_first(client: &Engine) -> bool {
    client.options.studio && enabled(client)
}

#[derive(Default)]
pub(super) struct Server(pub(super) Prediction);

impl crate::Extension for Server {}

pub(crate) struct Request {
    copies: Option<Vec<Tracked<SValue>>>,
    inputs: Option<FixedPacket>,
}

impl<T> Property<T> {
    fn map<U>(&self, convert: impl FnOnce(&T) -> U) -> Property<U> {
        Property { name: self.name, value: convert(&self.value), changed: self.changed }
    }
}

impl<T> Tracked<T> {
    fn map<U>(&self, convert: impl Fn(&T) -> U) -> Tracked<U> {
        Tracked { id: self.id, properties: self.properties.iter().map(|p| p.map(&convert)).collect() }
    }
}

pub(crate) fn request(client: &Engine, bridge: &Bridge) -> Request {
    let copies = client.extension::<Prediction>().and_then(|p| {
        p.membership_changed.replace(false).then(|| p.copies.borrow().iter().map(|copy| copy.map(SValue::of)).collect())
    });
    Request { copies, inputs: FixedPacket::take(client, bridge) }
}

impl Request {
    pub(crate) fn deliver(self, server: &Engine) {
        if let Some(copies) = self.copies {
            let prediction = &server.extension_or_insert_with(Server::default).0;
            *prediction.copies.borrow_mut() = copies.iter().map(|copy| copy.map(SValue::made)).collect();
        }
        if let Some(inputs) = self.inputs {
            inputs.deliver(server);
        }
    }
}

struct SentSample {
    id: InstanceId,
    attributes: Vec<(SStr, SValue)>,
    properties: Vec<Property<SValue>>,
}

pub(crate) struct Reply(Vec<(u64, Vec<SentSample>)>);

pub(crate) fn reply(server: &Engine) -> Reply {
    let Some(peer) = server.extension::<Server>() else { return Reply(Vec::new()) };
    Reply(peer.0.incoming.borrow_mut().drain(..).map(|confirmation| {
        let values = confirmation.values.into_iter().map(|(id, sample)| SentSample {
            id,
            attributes: sample.attributes.iter().map(|(name, value)| (SStr::of(name), SValue::of(value))).collect(),
            properties: sample.properties.iter().map(|p| p.map(SValue::of)).collect(),
        }).collect();
        (confirmation.step, values)
    }).collect())
}

impl Reply {
    pub(crate) fn deliver(self, client: &Engine, bridge: &Bridge) {
        if self.0.is_empty() || bridge.cut.get() { return; }
        let Some(prediction) = client.extension::<Prediction>() else { return };
        let due = bridge.frames[Side::Client.index()].get() + u64::from(bridge.latency);
        let mut copies = prediction.copies.borrow_mut();
        let mut incoming = prediction.incoming.borrow_mut();
        for (step, samples) in self.0 {
            let values = samples.into_iter().filter_map(|sample| {
                let copy = copies.iter_mut().find(|copy| copy.id == sample.id)?;
                // Keep the comparison baseline when another instance joins or leaves.
                copy.properties = sample.properties.iter().map(|p| p.map(SValue::made)).collect();
                let attributes = sample.attributes.iter().map(|(name, value)| (name.made(), value.made())).collect();
                Some((sample.id, Sample { attributes, properties: copy.properties.clone() }))
            }).collect();
            incoming.push_back(Confirmation { due, step, values });
        }
    }
}
