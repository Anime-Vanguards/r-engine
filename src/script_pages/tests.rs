use super::*;

#[test]
fn pages_come_back_whole_and_unused_ones_are_returned() {
    // (a pool of its own: other tests' VMs use the program's)
    let pool: &'static Pool = Box::leak(Box::new(Pool::new(16 * 1024)));
    let mut seen = std::collections::HashSet::new();
    let blocks: Vec<*mut u8> = (0..1000).map(|_| pool.take()).collect();
    for (index, &block) in blocks.iter().enumerate() {
        assert!(!block.is_null() && pool.owns(block) && seen.insert(block as usize) && (block as usize).is_multiple_of(16));
        unsafe { block.write_bytes(index as u8, SMALL) };
    }
    for (index, &block) in blocks.iter().enumerate() {
        let bytes = unsafe { std::slice::from_raw_parts(block, SMALL) };
        assert!(bytes.iter().all(|&byte| byte == index as u8), "another page wrote into page {index}");
    }
    for &block in &blocks {
        unsafe { pool.give(block) };
    }
    let (made, ready, gone) = pool.counts();
    assert_eq!((made, ready + gone), (1008, 1008));
    // nobody asks for a window: the next call returns them, all but the floor
    std::thread::sleep(std::time::Duration::from_millis(WINDOW_MS + 50));
    unsafe { pool.give(pool.take()) };
    std::thread::sleep(std::time::Duration::from_millis(WINDOW_MS + 50));
    unsafe { pool.give(pool.take()) };
    let (made, ready, gone) = pool.counts();
    assert!(made == 1008 && ready <= FLOOR + 1 && ready + gone == 1008, "{ready} ready, {gone} returned");
    // and they are memory again when they are asked for, each once
    let again: std::collections::HashSet<usize> = (0..1008).map(|_| pool.take()).inspect(|block| unsafe { block.write_bytes(7, SMALL) }).map(|block| block as usize).collect();
    assert_eq!((again.len(), pool.counts()), (1008, (1008, 0, 0)));
}

#[test]
fn threads_share_the_pool() {
    let pool: &'static Pool = Box::leak(Box::new(Pool::new(32 * 1024)));
    std::thread::scope(|scope| {
        for thread in 0..4u8 {
            scope.spawn(move || {
                let mut held: Vec<*mut u8> = Vec::new();
                for step in 0..20_000usize {
                    if step * 7 % 11 < 6 || held.is_empty() {
                        let block = pool.take();
                        unsafe { block.write_bytes(thread, LARGE) };
                        held.push(block);
                    } else {
                        let block = held.swap_remove(step * 31 % held.len());
                        assert!(unsafe { block.read() == thread && block.add(LARGE - 1).read() == thread });
                        unsafe { pool.give(block) };
                    }
                    if held.len() > 200 {
                        held.drain(..).for_each(|block| unsafe { pool.give(block) });
                    }
                }
                held.drain(..).for_each(|block| unsafe { pool.give(block) });
            });
        }
    });
    let (made, ready, gone) = pool.counts();
    assert_eq!(made, ready + gone);
}
