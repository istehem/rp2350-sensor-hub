use tokio::sync::mpsc::Receiver;
use tracing::debug;

pub async fn event_handler(mut receiver: Receiver<()>) {
    let dump_every = 360;
    let mut counter = 0;
    while receiver.recv().await.is_some() {
        counter += 1;
        debug!("got a notification, counter reached {}", counter);
        if counter >= dump_every {
            debug!("the threshold is reached, going to dump data.");
            counter = 0
        }
    }
}
