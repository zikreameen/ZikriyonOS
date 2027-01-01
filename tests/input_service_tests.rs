#[path = "../core/input/mod.rs"]
mod input;
use input::service::{EvdevRecord, InputDeviceKind, InputServiceError, InputServiceState, INPUT_EVENT_CAPACITY};
use input::{EV_KEY, EV_REL};
fn record(event_type: u16, code: u16, value: i32) -> EvdevRecord {
    EvdevRecord { seconds: 1, microseconds: 2, event_type, code, value }
}
#[test]
fn reconnect_advances_generation_and_rejects_old_events() {
    let mut s=InputServiceState::new(); let g1=s.connect(0,InputDeviceKind::Keyboard).unwrap();
    assert_eq!(s.connect(0,InputDeviceKind::Keyboard),Err(InputServiceError::SourceAlreadyConnected));
    s.disconnect(0,g1).unwrap(); let g2=s.connect(0,InputDeviceKind::Keyboard).unwrap();
    assert_ne!(g1,g2); assert_eq!(s.publish(0,g1,record(EV_KEY,30,1)),Err(InputServiceError::StaleGeneration));
}
#[test]
fn rejects_invalid_source_and_stale_disconnect() {
    let mut s=InputServiceState::new();
    assert_eq!(s.connect(9,InputDeviceKind::Touch),Err(InputServiceError::InvalidSource));
    let g=s.connect(2,InputDeviceKind::Touch).unwrap();
    assert_eq!(s.disconnect(2,g.wrapping_add(1)),Err(InputServiceError::StaleGeneration));
}
#[test]
fn preserves_source_identity_and_fifo_order() {
    let mut s=InputServiceState::new(); let g=s.connect(1,InputDeviceKind::Pointer).unwrap();
    s.publish(1,g,record(EV_KEY,272,1)).unwrap(); s.publish(1,g,record(EV_REL,0,8)).unwrap();
    let a=s.pop().unwrap(); let b=s.pop().unwrap();
    assert_eq!((a.source_id,a.source_generation,a.kind),(1,g,InputDeviceKind::Pointer));
    assert_eq!((a.code,b.code),(272,0)); assert_eq!(s.pop(),None);
}
#[test]
fn critical_events_evict_motion_when_queue_is_full() {
    let mut s=InputServiceState::new(); let g=s.connect(0,InputDeviceKind::Keyboard).unwrap();
    for i in 0..INPUT_EVENT_CAPACITY {
        let ty=if i==10 { EV_REL } else { EV_KEY };
        s.publish(0,g,record(ty,i as u16,1)).unwrap();
    }
    s.publish(0,g,record(EV_KEY,99,1)).unwrap(); assert_eq!(s.queued(),INPUT_EVENT_CAPACITY);
    let mut found=false; let mut count=0;
    while let Some(e)=s.pop() { if e.code==99 {found=true;} assert_ne!(e.code,10); count+=1; }
    assert!(found); assert_eq!(count,INPUT_EVENT_CAPACITY);
}
#[test]
fn disconnect_discards_only_events_from_that_source() {
    let mut s=InputServiceState::new(); let kg=s.connect(0,InputDeviceKind::Keyboard).unwrap();
    let pg=s.connect(1,InputDeviceKind::Pointer).unwrap();
    s.publish(0,kg,record(EV_KEY,30,1)).unwrap(); s.publish(1,pg,record(EV_REL,0,4)).unwrap();
    s.disconnect(0,kg).unwrap(); let e=s.pop().unwrap();
    assert_eq!((e.source_id,e.source_generation),(1,pg)); assert_eq!(s.pop(),None);
}


#[test]
fn producer_generations_are_preserved_and_old_incarnations_cannot_reconnect() {
    use input::service::{InputDeviceKind, InputServiceError, InputServiceState};

    let mut state = InputServiceState::new();
    assert_eq!(
        state.connect_with_generation(1, InputDeviceKind::Pointer, 0),
        Err(InputServiceError::InvalidGeneration)
    );
    assert_eq!(state.connect_with_generation(1, InputDeviceKind::Pointer, 41), Ok(()));
    assert_eq!(state.source(1).unwrap().generation, 41);
    assert_eq!(
        state.connect_with_generation(1, InputDeviceKind::Pointer, 42),
        Err(InputServiceError::SourceAlreadyConnected)
    );
    state.disconnect(1, 41).unwrap();
    assert_eq!(
        state.connect_with_generation(1, InputDeviceKind::Pointer, 41),
        Err(InputServiceError::StaleGeneration)
    );
    assert_eq!(state.connect_with_generation(1, InputDeviceKind::Pointer, 42), Ok(()));
    assert_eq!(state.source(1).unwrap().generation, 42);
}

#[test]
fn producer_event_frames_are_rejected_after_source_generation_changes() {
    use input::service::{EvdevRecord, InputDeviceKind, InputServiceError, InputServiceState};

    let mut state = InputServiceState::new();
    state.connect_with_generation(0, InputDeviceKind::Keyboard, 7).unwrap();
    let event = EvdevRecord {
        seconds: 1, microseconds: 2, event_type: 1, code: 30, value: 1,
    };
    state.disconnect(0, 7).unwrap();
    state.connect_with_generation(0, InputDeviceKind::Keyboard, 8).unwrap();
    assert_eq!(state.publish(0, 7, event), Err(InputServiceError::StaleGeneration));
    assert_eq!(state.publish(0, 8, event), Ok(()));
}
