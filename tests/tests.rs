#![allow(non_snake_case)]
#![allow(unused_parens)]

use std::sync::Arc;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};
use parking_lot::RwLock;
#[cfg(feature = "thread_priority")]
use thread_priority::ThreadPriority;
use singletonThread::SingletonThread;

#[test]
fn simple() {
	let testdefault = Arc::new(RwLock::new(0));
	let cloneintoThread = testdefault.clone();
	let mut testThread = SingletonThread::new(move || {
		let mut binding = cloneintoThread.write();
		println!("i'm running ! {}",*binding);
		*binding += 1;
	});
	
	let starttime = Instant::now();
	wait_until(Duration::from_secs(5), || {
		// check before launching: a run increments before its thread is released
		if (*testdefault.read() >= 15)
		{
			return true;
		}
		testThread.thread_launch();
		false
	});
	testThread.wait().unwrap();

	println!("duration \"simple\" : {}us",starttime.elapsed().as_micros());
	assert_eq!(*testdefault.read(), 15);
}

#[test]
fn looping() {
	let testdefault = Arc::new(RwLock::new(0));
	let cloneintoThread = testdefault.clone();
	let mut testThread = SingletonThread::new(move || {
		let clone = cloneintoThread.clone();
		let mut binding = clone.write();
		if(*binding<15)
		{
			*binding += 1;
		}
	});
	testThread.loop_set(true);
	
	let starttime = Instant::now();
	assert!(testThread.thread_launch());
	wait_until(Duration::from_secs(5), || *testdefault.read() >= 15);
	// the thread is still looping here: stop it and wait for it
	testThread.wait().unwrap();

	println!("duration \"looping\" : {}us",starttime.elapsed().as_micros());
	assert_eq!(*testdefault.read(), 15);
}

#[test]
fn delayed() {
	let state = Arc::new(RwLock::new(0u8));
	let cloneintoThread = state.clone();
	let mut testThread = SingletonThread::new(move || {
		sleep(Duration::from_micros(500));
		*cloneintoThread.write()+=1;
	});
	
	let starttime = Instant::now();
	testThread.thread_launch();
	testThread.thread_launch_delayable();

	wait_until(Duration::from_secs(5), || *state.read() >= 2);
	sleep(Duration::from_millis(10));
	testThread.wait().unwrap();

	println!("duration \"delayed\" : {}us",starttime.elapsed().as_micros());
	assert_eq!(*state.read(), 2);
}

/// wait until `cond` is true, fail the test after `timeout`
fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool)
{
	let start = Instant::now();
	while (!cond())
	{
		assert!(start.elapsed() < timeout, "condition not reached in {:?}", timeout);
		sleep(Duration::from_micros(50));
	}
}

#[test]
fn fnmut_not_sync() {
	// Cell is Send but not Sync: accepted since 3.0
	let localCounter = Cell::new(0u32);
	let shared = Arc::new(AtomicU32::new(0));
	let sharedInThread = shared.clone();
	let filterCalls = Cell::new(0u32);
	let mut testThread = SingletonThread::newFiltered(move || {
		localCounter.set(localCounter.get() + 1);
		sharedInThread.store(localCounter.get(), Ordering::SeqCst);
	}, move || {
		filterCalls.set(filterCalls.get() + 1);
		true
	});

	for expected in 1..=3
	{
		wait_until(Duration::from_secs(5), || testThread.thread_launch());
		wait_until(Duration::from_secs(5), || shared.load(Ordering::SeqCst) == expected);
	}
	testThread.wait().unwrap();
	assert_eq!(shared.load(Ordering::SeqCst), 3);
}

#[test]
fn send_and_sync() {
	fn assert_send_sync<T: Send + Sync>() {}
	assert_send_sync::<SingletonThread>();
}

#[test]
fn name() {
	let mut testThread = SingletonThread::new(|| {});
	assert_eq!(testThread.thread_getName(), None);
	testThread.thread_setName("worker");
	assert_eq!(testThread.thread_getName(), Some("worker"));

	let nameSeen = Arc::new(RwLock::new(None::<String>));
	let nameSeenInThread = nameSeen.clone();
	let mut namedThread = SingletonThread::new(move || {
		*nameSeenInThread.write() = std::thread::current().name().map(str::to_string);
	});
	namedThread.thread_setName("worker");
	assert!(namedThread.thread_launch());
	namedThread.wait().unwrap();
	assert_eq!(nameSeen.read().as_deref(), Some("worker"));
}

#[test]
fn fps() {
	let done = Arc::new(AtomicBool::new(false));
	let doneInThread = done.clone();
	let mut testThread = SingletonThread::new(move || {
		doneInThread.store(true, Ordering::SeqCst);
	});
	// 0 is treated as 1 fps: the thread stays busy ~1 s after its run
	testThread.duration_setFPS(0);
	let start = Instant::now();
	assert!(testThread.thread_launch());
	testThread.wait().unwrap();
	assert!(done.load(Ordering::SeqCst));
	assert!(start.elapsed() >= Duration::from_millis(990));

	// above the old u8 limit
	testThread.duration_setFPS(1000);
	let start = Instant::now();
	assert!(testThread.thread_launch());
	testThread.wait().unwrap();
	assert!(start.elapsed() >= Duration::from_micros(990));
	assert!(start.elapsed() < Duration::from_millis(500));
}

#[test]
fn delayable_launches_when_idle() {
	let count = Arc::new(AtomicU32::new(0));
	let countInThread = count.clone();
	let mut testThread = SingletonThread::new(move || {
		countInThread.fetch_add(1, Ordering::SeqCst);
	});
	assert!(testThread.thread_launch_delayable());
	testThread.wait().unwrap();
	assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[cfg(feature = "thread_priority")]
#[test]
fn priority() {
	let boolean = Arc::new(AtomicBool::new(false));
	let innerboolean = boolean.clone();
	let mut testThread = SingletonThread::new(move || {
		innerboolean.store(true, Ordering::Relaxed);
	});

	testThread.thread_setPriority(ThreadPriority::Max);
	assert!(testThread.thread_launch());

	wait_until(Duration::from_secs(5), || boolean.load(Ordering::Relaxed));
	testThread.wait().unwrap();
}

#[test]
fn delayable_refused_filter_does_not_arm() {
	let count = Arc::new(AtomicU32::new(0));
	let countInThread = count.clone();
	let allow = Arc::new(AtomicBool::new(false));
	let allowInFilter = allow.clone();
	let mut testThread = SingletonThread::newFiltered(move || {
		countInThread.fetch_add(1, Ordering::SeqCst);
	}, move || allowInFilter.load(Ordering::SeqCst));

	// nothing running and the filter refuses: no delayed run must be kept
	assert!(!testThread.thread_launch_delayable());
	allow.store(true, Ordering::SeqCst);
	assert!(testThread.thread_launch());
	wait_until(Duration::from_secs(5), || count.load(Ordering::SeqCst) >= 1);
	sleep(Duration::from_millis(50));
	testThread.wait().unwrap();
	assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn delayable_never_lost() {
	// each round: one launch + one delayable request = exactly 2 runs,
	// whether the request was delayed or launched immediately
	let count = Arc::new(AtomicU32::new(0));
	let countInThread = count.clone();
	let mut testThread = SingletonThread::new(move || {
		countInThread.fetch_add(1, Ordering::SeqCst);
	});

	for round in 1..=5000u32
	{
		wait_until(Duration::from_secs(5), || testThread.thread_launch());
		// jitter so the request lands at varying points of the thread's end of run
		let jitter = Instant::now();
		while (jitter.elapsed() < Duration::from_nanos(((round * 37) % 200) as u64 * 250)) {}
		testThread.thread_launch_delayable();
		wait_until(Duration::from_secs(2), || count.load(Ordering::SeqCst) >= round * 2);
		assert_eq!(count.load(Ordering::SeqCst), round * 2, "extra run at round {}", round);
	}
	testThread.wait().unwrap();
	assert_eq!(count.load(Ordering::SeqCst), 10000);
}

#[test]
fn relaunch_after_panic() {
	let count = Arc::new(AtomicU32::new(0));
	let countInThread = count.clone();
	let mut testThread = SingletonThread::new(move || {
		if (countInThread.fetch_add(1, Ordering::SeqCst) == 0)
		{
			panic!("expected test panic");
		}
	});

	assert!(testThread.thread_launch());
	wait_until(Duration::from_secs(5), || testThread.thread_launch());
	wait_until(Duration::from_secs(5), || count.load(Ordering::SeqCst) == 2);
	testThread.wait().unwrap();
}

#[test]
fn drop_stops_loop() {
	let count = Arc::new(AtomicU32::new(0));
	let countInThread = count.clone();
	let mut testThread = SingletonThread::new(move || {
		countInThread.fetch_add(1, Ordering::SeqCst);
	});
	testThread.duration_set(Duration::from_millis(1));
	testThread.loop_set(true);
	assert!(testThread.thread_launch());
	wait_until(Duration::from_secs(5), || count.load(Ordering::SeqCst) >= 3);

	drop(testThread);
	// without the "drop" feature the thread may still end its current run
	sleep(Duration::from_millis(50));
	let afterDrop = count.load(Ordering::SeqCst);
	sleep(Duration::from_millis(100));
	assert_eq!(count.load(Ordering::SeqCst), afterDrop);
}
