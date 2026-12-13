use crate::Measurement;
use ringbuffer::{AllocRingBuffer, RingBuffer};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::Receiver;
use tracing::{debug, warn};

pub async fn event_handler(
    mut receiver: Receiver<()>,
    measurements: Arc<Mutex<AllocRingBuffer<Measurement>>>,
) {
    let dump_every = 10; //360;
    let mut counter = 0;
    while receiver.recv().await.is_some() {
        counter += 1;
        debug!("Got a notification, counter reached {}.", counter);
        if counter >= dump_every {
            let lock_result = measurements.lock();
            match lock_result {
                Ok(measurements) => {
                    dump(&measurements, &counter);
                    counter = 0;
                }
                Err(_) => warn!("Couldn't acquire the data lock."),
            }
        }
    }
}

fn dump(measurements: &AllocRingBuffer<Measurement>, new_data_count: &i32) {
    debug!(
        "The threshold is reached, going to dump {} new data sets. Available data sets are: {}",
        new_data_count,
        measurements.len()
    );
    let _new_measurements: Vec<Measurement> = (1..=*new_data_count)
        .rev()
        .filter_map(|i| measurements.get_signed(-(i as isize)).copied())
        .collect();
}
