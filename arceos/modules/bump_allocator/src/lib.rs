#![no_std]

use allocator::{AllocError, AllocResult, BaseAllocator, ByteAllocator, PageAllocator};
use core::{alloc::Layout, ptr::NonNull};

/// Early memory allocator
/// Use it before formal bytes-allocator and pages-allocator can work!
/// This is a double-end memory range:
/// - Alloc bytes forward
/// - Alloc pages backward
///
/// [ bytes-used | avail-area | pages-used ]
/// |            | -->    <-- |            |
/// start       b_pos        p_pos       end
///
/// For bytes area, 'count' records number of allocations.
/// When it goes down to ZERO, free bytes-used area.
/// For pages area, it will never be freed!
///
pub struct EarlyAllocator<const SIZE: usize> {
    start: usize,
    end: usize,
    // bytes side (forward)
    bytes_start: usize,
    b_pos: usize,
    bytes_count: usize,
    // pages side (backward)
    p_pos: usize,
    pages_used: usize,
}

impl<const SIZE: usize> EarlyAllocator<SIZE> {
    pub const fn new() -> Self {
        Self {
            start: 0,
            end: 0,
            bytes_start: 0,
            b_pos: 0,
            bytes_count: 0,
            p_pos: 0,
            pages_used: 0,
        }
    }

    #[inline]
    const fn align_up(val: usize, align: usize) -> usize {
        debug_assert!(align.is_power_of_two());
        (val + align - 1) & !(align - 1)
    }

    #[inline]
    const fn align_down(val: usize, align: usize) -> usize {
        debug_assert!(align.is_power_of_two());
        val & !(align - 1)
    }
}

impl<const SIZE: usize> BaseAllocator for EarlyAllocator<SIZE> {
    fn init(&mut self, start: usize, size: usize) {
        self.start = start;
        self.end = start + size;
        self.bytes_start = start;
        self.b_pos = start;
        self.p_pos = self.end;
        self.bytes_count = 0;
        self.pages_used = 0;
    }

    fn add_memory(&mut self, _start: usize, _size: usize) -> AllocResult {
        // 简化：早期分配器不支持动态扩展，忽略新增内存
        Ok(())
    }
}

impl<const SIZE: usize> ByteAllocator for EarlyAllocator<SIZE> {
    fn alloc(&mut self, layout: Layout) -> AllocResult<NonNull<u8>> {
        let align = layout.align().max(core::mem::align_of::<usize>());
        let size = layout.size().max(1);
        let start = Self::align_up(self.b_pos, align);
        let end = start.saturating_add(size);
        if end > self.p_pos {
            return Err(AllocError::NoMemory);
        }
        self.b_pos = end;
        self.bytes_count = self.bytes_count.saturating_add(1);
        // SAFETY: `start < end <= p_pos <= end_of_region`, thus valid non-null
        let ptr = unsafe { NonNull::new_unchecked(start as *mut u8) };
        Ok(ptr)
    }

    fn dealloc(&mut self, _pos: NonNull<u8>, _layout: Layout) {
        // LIFO 约束无法保证，这里按计数归零时一键回收
        if self.bytes_count > 0 {
            self.bytes_count -= 1;
            if self.bytes_count == 0 {
                self.b_pos = self.bytes_start;
            }
        }
    }

    fn total_bytes(&self) -> usize {
        // 当前可被字节分配器管理的总范围（不包含已被页面端占用的尾部）
        self.p_pos.saturating_sub(self.bytes_start)
    }

    fn used_bytes(&self) -> usize {
        self.b_pos.saturating_sub(self.bytes_start)
    }

    fn available_bytes(&self) -> usize {
        self.p_pos.saturating_sub(self.b_pos)
    }
}

impl<const SIZE: usize> PageAllocator for EarlyAllocator<SIZE> {
    const PAGE_SIZE: usize = SIZE;

    fn alloc_pages(
        &mut self,
        num_pages: usize,
        align_pow2: usize,
    ) -> AllocResult<usize> {
        let bytes = num_pages.saturating_mul(Self::PAGE_SIZE);
        let align = align_pow2.max(Self::PAGE_SIZE).next_power_of_two();

        // 预留 pages 空间并按对齐向下
        if bytes > self.p_pos.saturating_sub(self.start) {
            return Err(AllocError::NoMemory);
        }
        let mut new_p = self.p_pos.saturating_sub(bytes);
        new_p = Self::align_down(new_p, align);
        if new_p < self.b_pos {
            return Err(AllocError::NoMemory);
        }
        self.p_pos = new_p;
        self.pages_used = self.pages_used.saturating_add(num_pages);
        Ok(new_p)
    }

    fn dealloc_pages(&mut self, pos: usize, num_pages: usize) {
        let expect = self.p_pos;
        let size = num_pages.saturating_mul(Self::PAGE_SIZE);
        // 仅支持栈式回收：必须按最近一次分配位置归还
        if pos == expect {
            self.p_pos = self.p_pos.saturating_add(size);
            self.pages_used = self.pages_used.saturating_sub(num_pages);
        }
    }

    fn total_pages(&self) -> usize {
        self.end.saturating_sub(self.start) / Self::PAGE_SIZE
    }

    fn used_pages(&self) -> usize {
        self.pages_used
    }

    fn available_pages(&self) -> usize {
        self.p_pos.saturating_sub(self.b_pos) / Self::PAGE_SIZE
    }
}