//! Query heaps. By default nothing runs on a GPU and results are synthetic;
//! with `VICTORY_NATIVE_OCCLUSION=1`, counted and binary occlusion queries are
//! measured on the native direct list and published through the ordered
//! landing path. Unsupported or ambiguous queries keep the synthetic path.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU64, Ordering},
};

use crate::object::{self, E_INVALIDARG, HRESULT, Iid, Object, QUERY_HEAP, Table, This, guid};
use crate::resource::PAGEABLE_IIDS;

#[cfg(windows)]
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_READBACK, D3D12_QUERY_HEAP_DESC,
    D3D12_QUERY_HEAP_TYPE_OCCLUSION, D3D12_QUERY_TYPE, D3D12_QUERY_TYPE_BINARY_OCCLUSION,
    D3D12_QUERY_TYPE_OCCLUSION, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12QueryHeap,
    ID3D12Resource,
};
#[cfg(windows)]
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

const HEAP_IIDS: [Iid; 4] = [
    guid(
        0x0d9658ae,
        0xed45,
        0x469e,
        [0xa6, 0x1d, 0x97, 0x0e, 0xc5, 0x83, 0xca, 0xb4],
    ),
    PAGEABLE_IIDS[0],
    PAGEABLE_IIDS[1],
    PAGEABLE_IIDS[2],
];

/// `D3D12_QUERY_HEAP_TYPE_OCCLUSION`. This is a heap type, not a
/// `D3D12_QUERY_TYPE`: one heap answers both counted and binary queries.
const HEAP_OCCLUSION: u32 = 0;
/// Largest native heap accepted by the prototype; larger heaps stay synthetic.
const NATIVE_MAX: u32 = 65_536;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Desc {
    kind: u32,
    count: u32,
    nodes: u32,
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotState {
    Available,
    Open,
    Ended,
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug)]
struct Slot {
    state: SlotState,
    kind: u32,
    list: usize,
    /// A fresh number for each recording of the host list behind `list`.
    recording: u64,
    generation: u64,
}

#[cfg(windows)]
impl Default for Slot {
    fn default() -> Self {
        Self {
            state: SlotState::Available,
            kind: 0,
            list: 0,
            recording: 0,
            generation: 0,
        }
    }
}

#[repr(C)]
struct Heap {
    object: Object,
    desc: Desc,
    #[cfg(windows)]
    native: Option<ID3D12QueryHeap>,
    #[cfg(windows)]
    slots: Mutex<Vec<Slot>>,
}

/// Device method.
pub(crate) extern "system" fn create(
    _: This,
    desc: *const Desc,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    // SAFETY: the title passes a description (null is tolerated).
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    tracing::debug!(?desc, "query heap");
    audit_heap(desc);
    #[cfg(windows)]
    let native = native_heap(&desc);
    #[cfg(windows)]
    let slots = Mutex::new(vec![
        Slot::default();
        usize::min(desc.count as usize, NATIVE_MAX as usize)
    ]);
    let heap = Box::new(Heap {
        object: Object::new(&FUNCTIONS),
        desc,
        #[cfg(windows)]
        native,
        #[cfg(windows)]
        slots,
    });
    object::hand_out(QUERY_HEAP, heap, iid, &HEAP_IIDS, out)
}

/// Creates the opt-in native heap for occlusion queries only.
#[cfg(windows)]
fn native_heap(desc: &Desc) -> Option<ID3D12QueryHeap> {
    if !native_on() {
        return None;
    }
    make_native(desc)
}

/// The first failed allocation carries the exact HRESULT; later ones are
/// counted, not logged once per query.
#[cfg(windows)]
fn warn_heap_failure(error: &windows::core::Error, count: u32) {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_ok() {
        tracing::warn!(error = %error, count, "no native occlusion heap; queries stay synthetic");
    }
}

#[cfg(windows)]
fn warn_readback_failure(error: &windows::core::Error, bytes: u64) {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_ok() {
        tracing::warn!(error = %error, bytes, "no occlusion readback; queries stay synthetic");
    }
}

#[cfg(windows)]
fn warn_null_readback(bytes: u64) {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_ok() {
        tracing::warn!(bytes, "occlusion readback mapped null; queries stay synthetic");
    }
}

/// Creation is unrecorded: this is our heap, not a title heap replay should
/// materialize. Tests call this directly so they do not depend on the switch.
#[cfg(windows)]
pub(crate) fn make_native(desc: &Desc) -> Option<ID3D12QueryHeap> {
    if desc.kind != HEAP_OCCLUSION || desc.count == 0 || desc.count > NATIVE_MAX {
        return None;
    }
    let host = crate::host::host()?;
    #[cfg(all(windows, feature = "diagnostics"))]
    let _unrecorded = crate::replay::record::unrecorded();
    let mut heap = None;
    let made = unsafe {
        host.device.CreateQueryHeap(
            &D3D12_QUERY_HEAP_DESC {
                Type: D3D12_QUERY_HEAP_TYPE_OCCLUSION,
                Count: desc.count,
                NodeMask: 0,
            },
            &mut heap,
        )
    };
    match made {
        Ok(()) => {
            audit_native_heap(true);
            heap
        }
        Err(e) => {
            warn_heap_failure(&e, desc.count);
            audit_native_heap(false);
            None
        }
    }
}

extern "system" fn query(this: This, iid: *const Iid, out: *mut This) -> HRESULT {
    object::answer(
        QUERY_HEAP,
        iid,
        object::is(iid, &HEAP_IIDS).then_some(this),
        out,
    )
}
extern "system" fn release(this: This) -> u32 {
    object::release_boxed::<Heap>(this)
}

/// IUnknown 3, object 4, device child 1.
static FUNCTIONS: Table<24> = {
    let mut f = object::d3d12_object(object::missing_table::<QUERY_HEAP, 24>());
    f[0] = query as *const ();
    f[2] = release as *const ();
    f[7] = object::parent_device as *const (); // 0x38
    Table(f)
};

/// Bounded usage audit for the native-occlusion experiment. The counters are
/// cumulative; `report_audit` prints them at frame boundaries. No result is
/// substituted and no query recording changes when this is on.
const AUDIT_SAMPLES: usize = 32;
const HEAP_KINDS: usize = 4;
const LIST_TYPES: usize = 4;
const NATIVE_REJECTS: usize = 8;

/// Bounded reasons for a native query staying synthetic. Counted only when
/// the audit switch is on, so a run says why the opt-in path did not engage
/// without a line per query.
pub(crate) mod reject {
    pub(crate) const NO_HOST: u32 = 0;
    pub(crate) const NO_HEAP: u32 = 1;
    pub(crate) const NO_NATIVE_HEAP: u32 = 2;
    pub(crate) const STATE: u32 = 3;
    pub(crate) const RANGE: u32 = 4;
    pub(crate) const BUFFER: u32 = 5;
    pub(crate) const READBACK: u32 = 6;
    pub(crate) const OTHER: u32 = 7;
}

#[allow(dead_code)] // Logged through `Debug` in the audit report.
#[derive(Clone, Copy, Debug)]
struct MarkSample {
    begin: bool,
    kind: u32,
    index: u32,
    heap: usize,
    list: usize,
    list_type: u32,
}

#[allow(dead_code)] // Logged through `Debug` in the audit report.
#[derive(Clone, Copy, Debug)]
struct ResolveSample {
    kind: u32,
    first: u32,
    count: u32,
    heap: usize,
    buffer: usize,
    offset: u64,
    data: usize,
    size: u64,
}

struct Audit {
    heaps: AtomicU64,
    heap_kinds: [AtomicU64; HEAP_KINDS],
    begins: AtomicU64,
    ends: AtomicU64,
    begins_by_kind: [AtomicU64; HEAP_KINDS],
    ends_by_kind: [AtomicU64; HEAP_KINDS],
    list_types: [AtomicU64; LIST_TYPES],
    resolve_calls: AtomicU64,
    requested_results: AtomicU64,
    valid_results: AtomicU64,
    occlusion_resolves: AtomicU64,
    occlusion_valid_results: AtomicU64,
    null_buffers: AtomicU64,
    overflows: AtomicU64,
    out_of_bounds: AtomicU64,
    native_eligible: AtomicU64,
    native_unsupported: AtomicU64,
    native_rejected: AtomicU64,
    native_rejects: [AtomicU64; NATIVE_REJECTS],
    native_heaps: AtomicU64,
    native_heap_failures: AtomicU64,
    native_marks: AtomicU64,
    native_resolves: AtomicU64,
    native_results: AtomicU64,
    native_zero_results: AtomicU64,
    native_nonzero_results: AtomicU64,
    native_fallbacks: AtomicU64,
    native_readback_failures: AtomicU64,
    native_read_failures: AtomicU64,
    lists: Mutex<Vec<usize>>,
    marks: Mutex<Vec<MarkSample>>,
    resolves: Mutex<Vec<ResolveSample>>,
}

impl Audit {
    const fn new() -> Self {
        Self {
            heaps: AtomicU64::new(0),
            heap_kinds: [const { AtomicU64::new(0) }; HEAP_KINDS],
            begins: AtomicU64::new(0),
            ends: AtomicU64::new(0),
            begins_by_kind: [const { AtomicU64::new(0) }; HEAP_KINDS],
            ends_by_kind: [const { AtomicU64::new(0) }; HEAP_KINDS],
            list_types: [const { AtomicU64::new(0) }; LIST_TYPES],
            resolve_calls: AtomicU64::new(0),
            requested_results: AtomicU64::new(0),
            valid_results: AtomicU64::new(0),
            occlusion_resolves: AtomicU64::new(0),
            occlusion_valid_results: AtomicU64::new(0),
            null_buffers: AtomicU64::new(0),
            overflows: AtomicU64::new(0),
            out_of_bounds: AtomicU64::new(0),
            native_eligible: AtomicU64::new(0),
            native_unsupported: AtomicU64::new(0),
            native_rejected: AtomicU64::new(0),
            native_rejects: [const { AtomicU64::new(0) }; NATIVE_REJECTS],
            native_heaps: AtomicU64::new(0),
            native_heap_failures: AtomicU64::new(0),
            native_marks: AtomicU64::new(0),
            native_resolves: AtomicU64::new(0),
            native_results: AtomicU64::new(0),
            native_zero_results: AtomicU64::new(0),
            native_nonzero_results: AtomicU64::new(0),
            native_fallbacks: AtomicU64::new(0),
            native_readback_failures: AtomicU64::new(0),
            native_read_failures: AtomicU64::new(0),
            lists: Mutex::new(Vec::new()),
            marks: Mutex::new(Vec::new()),
            resolves: Mutex::new(Vec::new()),
        }
    }

    fn kind(kind: u32) -> usize {
        (kind as usize).min(HEAP_KINDS - 1)
    }

    fn list_type(list_type: u32) -> usize {
        (list_type as usize).min(LIST_TYPES - 1)
    }
}

static AUDIT: Audit = Audit::new();

fn audit_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VICTORY_QUERY_AUDIT"))
}

/// The native occlusion experiment is opt-in and Windows-only. The synthetic
/// path stays the control whenever this is off.
pub(crate) fn native_on() -> bool {
    #[cfg(windows)]
    {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| crate::switch::on("VICTORY_NATIVE_OCCLUSION"))
    }
    #[cfg(not(windows))]
    false
}

pub(crate) fn audit_native_eligible() {
    if audit_on() {
        AUDIT.native_eligible.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_unsupported() {
    if audit_on() {
        AUDIT.native_unsupported.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_rejected(reason: u32) {
    if audit_on() {
        AUDIT.native_rejected.fetch_add(1, Ordering::Relaxed);
        AUDIT.native_rejects[reason.min(NATIVE_REJECTS as u32 - 1) as usize]
            .fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_heap(made: bool) {
    if !audit_on() {
        return;
    }
    if made {
        AUDIT.native_heaps.fetch_add(1, Ordering::Relaxed);
    } else {
        AUDIT.native_heap_failures.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_mark() {
    if audit_on() {
        AUDIT.native_marks.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_resolve(count: u32) {
    if audit_on() {
        AUDIT.native_resolves.fetch_add(1, Ordering::Relaxed);
        AUDIT
            .native_results
            .fetch_add(u64::from(count), Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_fallback() {
    if audit_on() {
        AUDIT.native_fallbacks.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_zero() {
    if audit_on() {
        AUDIT.native_zero_results.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_nonzero() {
    if audit_on() {
        AUDIT.native_nonzero_results.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_readback_failure() {
    if audit_on() {
        AUDIT.native_readback_failures.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_native_read_failure() {
    if audit_on() {
        AUDIT.native_read_failures.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_heap(desc: Desc) {
    if !audit_on() {
        return;
    }
    AUDIT.heaps.fetch_add(1, Ordering::Relaxed);
    AUDIT.heap_kinds[Audit::kind(desc.kind)].fetch_add(1, Ordering::Relaxed);
}

#[cfg(windows)]
fn query_type(kind: u32) -> Option<D3D12_QUERY_TYPE> {
    match kind {
        0 => Some(D3D12_QUERY_TYPE_OCCLUSION),
        1 => Some(D3D12_QUERY_TYPE_BINARY_OCCLUSION),
        _ => None,
    }
}

#[cfg(windows)]
fn heap_ref(heap: This) -> Option<&'static Heap> {
    if heap.is_null() {
        return None;
    }
    // SAFETY: the title passes one of our query heaps while it records.
    Some(unsafe { &*heap.cast::<Heap>() })
}

/// Validates and advances one Begin/End marker. State is per native heap and
/// index, and retains the query type and recording list. Cross-list, mixed
/// type, double-begin and unmatched-end cases stay synthetic.
#[cfg(windows)]
fn mark_state(
    heap: &Heap,
    kind: u32,
    index: u32,
    list: usize,
    recording: u64,
    begin: bool,
) -> Option<D3D12_QUERY_TYPE> {
    query_type(kind)?;
    let mut slots = heap.slots.lock().unwrap_or_else(|e| e.into_inner());
    let at = slots.get_mut(index as usize)?;
    let next = match (
        begin,
        at.state,
        at.kind,
        at.list,
        at.recording,
    ) {
        (true, SlotState::Available | SlotState::Ended, _, _, _) => Slot {
            state: SlotState::Open,
            kind,
            list,
            recording,
            generation: at.generation.wrapping_add(1),
        },
        (false, SlotState::Open, marked_kind, marked_list, marked_recording)
            if marked_kind == kind && marked_list == list && marked_recording == recording =>
        {
            Slot {
                state: SlotState::Ended,
                ..*at
            }
        }
        _ => return None,
    };
    *at = next;
    Some(query_type(kind)?)
}

#[cfg(windows)]
pub(crate) fn native_mark(
    heap: This,
    kind: u32,
    index: u32,
    list: usize,
    recording: u64,
    begin: bool,
) -> Result<(ID3D12QueryHeap, D3D12_QUERY_TYPE), u32> {
    if !native_on() {
        return Err(reject::OTHER);
    }
    let Some(heap) = heap_ref(heap) else {
        return Err(reject::NO_HEAP);
    };
    let Some(native) = heap.native.clone() else {
        return Err(reject::NO_NATIVE_HEAP);
    };
    let Some(query) = mark_state(heap, kind, index, list, recording, begin) else {
        return Err(reject::STATE);
    };
    audit_native_mark();
    Ok((native, query))
}

/// Validates the whole range before consuming any of it. A resolve may only
/// cover ended indices of one query type, marked on this same direct list.
#[cfg(windows)]
fn resolve_state(
    heap: &Heap,
    kind: u32,
    first: u32,
    count: u32,
    list: usize,
    recording: u64,
) -> Option<D3D12_QUERY_TYPE> {
    let query = query_type(kind)?;
    if count == 0 {
        return None;
    }
    let end = first.checked_add(count)?;
    let mut slots = heap.slots.lock().unwrap_or_else(|e| e.into_inner());
    if end as usize > slots.len() {
        return None;
    }
    for at in &slots[first as usize..end as usize] {
        if at.state != SlotState::Ended
            || at.kind != kind
            || at.list != list
            || at.recording != recording
        {
            return None;
        }
    }
    for at in &mut slots[first as usize..end as usize] {
        at.state = SlotState::Available;
        at.kind = 0;
        at.list = 0;
        at.recording = 0;
        at.generation = at.generation.wrapping_add(1);
    }
    Some(query)
}

#[cfg(windows)]
pub(crate) fn native_resolve(
    heap: This,
    kind: u32,
    first: u32,
    count: u32,
    list: usize,
    recording: u64,
) -> Result<(ID3D12QueryHeap, D3D12_QUERY_TYPE), u32> {
    if !native_on() {
        return Err(reject::OTHER);
    }
    let Some(heap) = heap_ref(heap) else {
        return Err(reject::NO_HEAP);
    };
    let Some(native) = heap.native.clone() else {
        return Err(reject::NO_NATIVE_HEAP);
    };
    let Some(query) = resolve_state(heap, kind, first, count, list, recording) else {
        return Err(reject::RANGE);
    };
    Ok((native, query))
}

#[cfg(all(test, windows, feature = "diagnostics"))]
pub(crate) fn test_native(count: u32) -> Option<ID3D12QueryHeap> {
    make_native(&Desc {
        kind: HEAP_OCCLUSION,
        count,
        nodes: 0,
    })
}

/// A fresh mapped readback for `count` u64 results. Mapping once keeps the
/// CPU wait out of `ResolveQueryData`; the values are read only at landing.
#[cfg(windows)]
pub(crate) fn readback(count: u32) -> Option<std::sync::Arc<crate::queue::OcclusionBack>> {
    if count == 0 {
        return None;
    }
    let host = crate::host::host()?;
    let bytes = u64::from(count) * 8;
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_READBACK,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    #[cfg(all(windows, feature = "diagnostics"))]
    let _unrecorded = crate::replay::record::unrecorded();
    let mut buffer: Option<ID3D12Resource> = None;
    let mut data = std::ptr::null_mut();
    let made = unsafe {
        host.device
            .CreateCommittedResource(
                &heap,
                windows::Win32::Graphics::Direct3D12::D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut buffer,
            )
            .and_then(|()| {
                let buffer = buffer.as_ref().ok_or_else(windows::core::Error::empty)?;
                buffer.Map(0, None, Some(&mut data))
            })
    };
    let buffer = match made {
        Ok(()) => buffer?,
        Err(e) => {
            warn_readback_failure(&e, bytes);
            audit_native_readback_failure();
            audit_native_fallback();
            return None;
        }
    };
    if data.is_null() {
        warn_null_readback(bytes);
        audit_native_readback_failure();
        audit_native_fallback();
        return None;
    }
    // SAFETY: a fresh mapping of exactly `bytes` bytes.
    unsafe { std::ptr::write_bytes(data, 0, bytes as usize) };
    Some(std::sync::Arc::new(crate::queue::OcclusionBack::new(
        buffer,
        data.cast(),
        bytes,
    )))
}

pub(crate) fn audit_mark(begin: bool, list: This, heap: This, kind: u32, index: u32) {
    if !audit_on() {
        return;
    }
    let kinds = if begin {
        AUDIT.begins.fetch_add(1, Ordering::Relaxed);
        &AUDIT.begins_by_kind
    } else {
        AUDIT.ends.fetch_add(1, Ordering::Relaxed);
        &AUDIT.ends_by_kind
    };
    kinds[Audit::kind(kind)].fetch_add(1, Ordering::Relaxed);

    // 0 direct, 1 bundle, 2 compute, 3 copy (or a malformed list pointer).
    let list_type = if list.is_null() {
        u32::MAX
    } else {
        #[cfg(windows)]
        {
            crate::list::list_type(list)
        }
        #[cfg(not(windows))]
        {
            u32::MAX
        }
    };
    AUDIT.list_types[Audit::list_type(list_type)].fetch_add(1, Ordering::Relaxed);

    let address = list as usize;
    if address != 0 {
        let mut lists = AUDIT.lists.lock().unwrap_or_else(|e| e.into_inner());
        if !lists.contains(&address) && lists.len() < AUDIT_SAMPLES {
            lists.push(address);
        }
    }
    let mut marks = AUDIT.marks.lock().unwrap_or_else(|e| e.into_inner());
    if marks.len() == AUDIT_SAMPLES {
        marks.remove(0);
    }
    marks.push(MarkSample {
        begin,
        kind,
        index,
        heap: heap as usize,
        list: address,
        list_type,
    });
}

pub(crate) fn audit_resolve_call(kind: u32, count: u32, _heap: This) {
    if !audit_on() {
        return;
    }
    AUDIT.resolve_calls.fetch_add(1, Ordering::Relaxed);
    AUDIT
        .requested_results
        .fetch_add(u64::from(count), Ordering::Relaxed);
    if kind <= 1 {
        AUDIT.occlusion_resolves.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn audit_resolve_valid(
    kind: u32,
    heap: This,
    first: u32,
    count: u32,
    buffer: This,
    offset: u64,
    data: *const u8,
    size: u64,
) {
    if !audit_on() {
        return;
    }
    let results = u64::from(count);
    AUDIT.valid_results.fetch_add(results, Ordering::Relaxed);
    if kind <= 1 {
        AUDIT
            .occlusion_valid_results
            .fetch_add(results, Ordering::Relaxed);
    }
    let mut resolves = AUDIT.resolves.lock().unwrap_or_else(|e| e.into_inner());
    if resolves.len() == AUDIT_SAMPLES {
        resolves.remove(0);
    }
    resolves.push(ResolveSample {
        kind,
        first,
        count,
        heap: heap as usize,
        buffer: buffer as usize,
        offset,
        data: data as usize,
        size,
    });
}

pub(crate) fn audit_resolve_null_buffer(count: u32) {
    if !audit_on() {
        return;
    }
    AUDIT
        .null_buffers
        .fetch_add(u64::from(count), Ordering::Relaxed);
}

pub(crate) fn audit_resolve_overflow(count: u32) {
    if !audit_on() {
        return;
    }
    AUDIT
        .overflows
        .fetch_add(u64::from(count), Ordering::Relaxed);
}

pub(crate) fn audit_resolve_out_of_bounds(count: u32) {
    if !audit_on() {
        return;
    }
    AUDIT
        .out_of_bounds
        .fetch_add(u64::from(count), Ordering::Relaxed);
}

/// A periodic summary, never one line per query. Frames are capped at 30 by
/// the approved launch, so 300 frames is about ten seconds of scene time.
pub(crate) fn report_audit(frame: u64) {
    if !audit_on() || frame % 300 != 0 {
        return;
    }
    let heap_kinds: [u64; HEAP_KINDS] =
        std::array::from_fn(|i| AUDIT.heap_kinds[i].load(Ordering::Relaxed));
    let begins_by_kind: [u64; HEAP_KINDS] =
        std::array::from_fn(|i| AUDIT.begins_by_kind[i].load(Ordering::Relaxed));
    let ends_by_kind: [u64; HEAP_KINDS] =
        std::array::from_fn(|i| AUDIT.ends_by_kind[i].load(Ordering::Relaxed));
    let list_types: [u64; LIST_TYPES] =
        std::array::from_fn(|i| AUDIT.list_types[i].load(Ordering::Relaxed));
    let native_rejects: [u64; NATIVE_REJECTS] =
        std::array::from_fn(|i| AUDIT.native_rejects[i].load(Ordering::Relaxed));
    let lists = AUDIT
        .lists
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let marks = AUDIT
        .marks
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let resolves = AUDIT
        .resolves
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    tracing::info!(
        frame,
        heaps = AUDIT.heaps.load(Ordering::Relaxed),
        heap_counted = heap_kinds[0],
        heap_binary_timestamp = heap_kinds[1],
        heap_other = heap_kinds[2] + heap_kinds[3],
        begins = AUDIT.begins.load(Ordering::Relaxed),
        ends = AUDIT.ends.load(Ordering::Relaxed),
        begin_counted = begins_by_kind[0],
        end_counted = ends_by_kind[0],
        begin_binary = begins_by_kind[1],
        end_binary = ends_by_kind[1],
        direct_marks = list_types[0],
        bundle_marks = list_types[1],
        compute_marks = list_types[2],
        copy_or_other_marks = list_types[3],
        resolve_calls = AUDIT.resolve_calls.load(Ordering::Relaxed),
        requested_results = AUDIT.requested_results.load(Ordering::Relaxed),
        valid_results = AUDIT.valid_results.load(Ordering::Relaxed),
        occlusion_resolves = AUDIT.occlusion_resolves.load(Ordering::Relaxed),
        occlusion_valid_results = AUDIT.occlusion_valid_results.load(Ordering::Relaxed),
        null_buffers = AUDIT.null_buffers.load(Ordering::Relaxed),
        overflows = AUDIT.overflows.load(Ordering::Relaxed),
        out_of_bounds = AUDIT.out_of_bounds.load(Ordering::Relaxed),
        native_eligible = AUDIT.native_eligible.load(Ordering::Relaxed),
        native_unsupported = AUDIT.native_unsupported.load(Ordering::Relaxed),
        native_rejected = AUDIT.native_rejected.load(Ordering::Relaxed),
        native_reject_no_host = native_rejects[reject::NO_HOST as usize],
        native_reject_no_heap = native_rejects[reject::NO_HEAP as usize],
        native_reject_no_native_heap = native_rejects[reject::NO_NATIVE_HEAP as usize],
        native_reject_state = native_rejects[reject::STATE as usize],
        native_reject_range = native_rejects[reject::RANGE as usize],
        native_reject_buffer = native_rejects[reject::BUFFER as usize],
        native_reject_readback = native_rejects[reject::READBACK as usize],
        native_reject_other = native_rejects[reject::OTHER as usize],
        native_heaps = AUDIT.native_heaps.load(Ordering::Relaxed),
        native_heap_failures = AUDIT.native_heap_failures.load(Ordering::Relaxed),
        native_marks = AUDIT.native_marks.load(Ordering::Relaxed),
        native_resolves = AUDIT.native_resolves.load(Ordering::Relaxed),
        native_results = AUDIT.native_results.load(Ordering::Relaxed),
        native_zero_results = AUDIT.native_zero_results.load(Ordering::Relaxed),
        native_nonzero_results = AUDIT.native_nonzero_results.load(Ordering::Relaxed),
        native_fallbacks = AUDIT.native_fallbacks.load(Ordering::Relaxed),
        native_readback_failures = AUDIT.native_readback_failures.load(Ordering::Relaxed),
        native_read_failures = AUDIT.native_read_failures.load(Ordering::Relaxed),
        lists = ?lists,
        marks = ?marks,
        resolves = ?resolves,
        "query audit"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::{E_NOINTERFACE, E_POINTER, S_FALSE, S_OK, slot};

    #[test]
    fn null_descriptions_are_rejected() {
        let mut heap = std::ptr::null();
        assert_eq!(
            create(std::ptr::null(), std::ptr::null(), &HEAP_IIDS[0], &mut heap),
            E_INVALIDARG
        );
        assert!(heap.is_null());
        // The description is checked first: a probe with no room for the
        // heap fails on it rather than answering S_FALSE.
        assert_eq!(
            create(
                std::ptr::null(),
                std::ptr::null(),
                &HEAP_IIDS[0],
                std::ptr::null_mut()
            ),
            E_INVALIDARG
        );
    }

    #[test]
    fn creation_without_an_out_pointer_only_probes() {
        let desc = Desc {
            kind: 1, // timestamps
            count: 64,
            nodes: 0,
        };
        // A known interface with no out pointer asks whether creation would
        // succeed; the heap is dropped instead of handed out.
        assert_eq!(
            create(std::ptr::null(), &desc, &HEAP_IIDS[0], std::ptr::null_mut()),
            S_FALSE
        );
        // A null interface id is tolerated: no interface, no heap.
        let mut heap = std::ptr::null();
        assert_eq!(
            create(std::ptr::null(), &desc, std::ptr::null(), &mut heap),
            E_NOINTERFACE
        );
        assert!(heap.is_null());
    }

    #[test]
    fn heaps_answer_their_interfaces_and_count_references() {
        let desc = Desc {
            kind: 0, // occlusion
            count: 8,
            nodes: 0,
        };
        let null = std::ptr::null();
        let mut heap = null;
        assert_eq!(create(null, &desc, &HEAP_IIDS[0], &mut heap), S_OK);
        assert!(!heap.is_null());
        let query = slot::<extern "system" fn(This, *const Iid, *mut This) -> HRESULT>(heap, 0x0);
        // Every interface the heap answers to hands out the same object.
        for iid in &HEAP_IIDS {
            let mut out = null;
            assert_eq!(query(heap, iid, &mut out), S_OK);
            assert_eq!(out as usize, heap as usize);
        }
        // An unknown interface writes null behind and reports it missing.
        let unknown = [0u8; 16];
        let mut out = heap;
        assert_eq!(query(heap, &unknown, &mut out), E_NOINTERFACE);
        assert!(out.is_null());
        // A null interface id is tolerated rather than matched.
        let mut out = heap;
        assert_eq!(query(heap, std::ptr::null(), &mut out), E_NOINTERFACE);
        assert!(out.is_null());
        // No room for the answer is a pointer error.
        assert_eq!(query(heap, &unknown, std::ptr::null_mut()), E_POINTER);
        // References: one from creation, four from the queries, one added;
        // each release hands back what is left, the last frees the heap.
        assert_eq!(slot::<extern "system" fn(This) -> u32>(heap, 0x8)(heap), 6);
        let release = slot::<extern "system" fn(This) -> u32>(heap, 0x10);
        for left in [5, 4, 3, 2, 1, 0] {
            assert_eq!(release(heap), left);
        }
    }

    #[cfg(windows)]
    const RECORDING: u64 = 7;

    #[cfg(windows)]
    fn state_heap(count: u32) -> Heap {
        Heap {
            object: Object::new(&FUNCTIONS),
            desc: Desc {
                kind: HEAP_OCCLUSION,
                count,
                nodes: 0,
            },
            native: None,
            slots: Mutex::new(vec![Slot::default(); count as usize]),
        }
    }

    #[cfg(windows)]
    #[test]
    fn native_state_is_per_index_type_and_list() {
        let heap = state_heap(4);
        let list = 0x1000usize;
        assert!(mark_state(&heap, 0, 0, list, RECORDING, true).is_some());
        // Double begin, wrong type end and cross-list end are all refused and
        // leave the first marker open.
        assert!(mark_state(&heap, 0, 0, list, RECORDING, true).is_none());
        assert!(mark_state(&heap, 1, 0, list, RECORDING, false).is_none());
        assert!(mark_state(&heap, 0, 0, list + 1, RECORDING, false).is_none());
        assert!(mark_state(&heap, 0, 0, list, RECORDING, false).is_some());
        // A partially invalid range must consume none of its valid entries.
        assert!(resolve_state(&heap, 0, 0, 2, list, RECORDING).is_none());
        assert!(resolve_state(&heap, 0, 0, 1, list + 1, RECORDING).is_none());
        assert!(resolve_state(&heap, 0, 0, 1, list, RECORDING).is_some());
        assert!(resolve_state(&heap, 0, 0, 1, list, RECORDING).is_none());
        // An ended index can be marked again.
        assert!(mark_state(&heap, 0, 0, list, RECORDING, true).is_some());
    }

    #[cfg(windows)]
    #[test]
    fn native_state_rejects_a_list_recording_after_reset() {
        let heap = state_heap(2);
        let list = 0x3000usize;
        assert!(mark_state(&heap, 0, 0, list, RECORDING, true).is_some());
        assert!(mark_state(&heap, 0, 0, list, RECORDING, false).is_some());
        // The same title list pointer after a host-list reset is a different
        // recording. Its resolve must not consume the stale ended pair.
        assert!(
            resolve_state(&heap, 0, 0, 1, list, RECORDING + 1).is_none(),
            "stale query crossed a list reset"
        );
        assert!(resolve_state(&heap, 0, 0, 1, list, RECORDING).is_some());
        assert!(mark_state(&heap, 0, 0, list, RECORDING + 1, true).is_some());
    }

    #[cfg(windows)]
    #[test]
    fn native_resolve_rejects_unmatched_and_mixed_ranges() {
        let heap = state_heap(4);
        let list = 0x2000usize;
        assert!(
            mark_state(&heap, 0, 0, list, RECORDING, false).is_none(),
            "end without begin"
        );
        assert!(mark_state(&heap, 0, 0, list, RECORDING, true).is_some());
        assert!(mark_state(&heap, 1, 1, list, RECORDING, true).is_some());
        assert!(mark_state(&heap, 0, 0, list, RECORDING, false).is_some());
        assert!(mark_state(&heap, 1, 1, list, RECORDING, false).is_some());
        // One counted and one binary index cannot share a native resolve call.
        assert!(resolve_state(&heap, 0, 0, 2, list, RECORDING).is_none());
        assert!(resolve_state(&heap, 0, 0, 1, list, RECORDING).is_some());
        assert!(resolve_state(&heap, 1, 1, 1, list, RECORDING).is_some());
        // Out-of-range and zero-count resolutions consume nothing.
        assert!(resolve_state(&heap, 0, 3, 2, list, RECORDING).is_none());
        assert!(resolve_state(&heap, 0, 0, 0, list, RECORDING).is_none());
        assert!(
            mark_state(&heap, 0, 0, list, RECORDING, true).is_some(),
            "re-begin after resolve"
        );
    }

    #[cfg(windows)]
    #[test]
    fn measured_results_land_with_a_visible_fallback() {
        use crate::queue::Written;

        let Some(back) = readback(2) else { return };
        // SAFETY: two u64 slots in a fresh mapping.
        unsafe {
            back.data().cast::<u64>().write(7);
            back.data().add(8).cast::<u64>().write(0);
        }
        let buffer = crate::resource::test_buffer(24);
        let Some((data, _)) = crate::resource::buffer_bytes(buffer) else {
            let release = |o: This| slot::<extern "system" fn(This) -> u32>(o, 0x10)(o);
            assert_eq!(release(buffer), 0);
            return;
        };
        // SAFETY: the test buffer holds 24 bytes.
        unsafe { data.write_bytes(0xaa, 24) };
        Written::Occlusion(back.clone(), 0, 999).write(data, 8);
        // SAFETY: the same buffer, second and third slots.
        unsafe {
            Written::Occlusion(back.clone(), 8, 999).write(data.add(8), 8);
            Written::Occlusion(back.clone(), 16, 999).write(data.add(16), 8);
            let got = std::slice::from_raw_parts(data, 24);
            assert_eq!(&got[..8], &7u64.to_ne_bytes());
            assert_eq!(&got[8..16], &0u64.to_ne_bytes());
            assert_eq!(&got[16..24], &999u64.to_ne_bytes());
        }
        let release = |o: This| slot::<extern "system" fn(This) -> u32>(o, 0x10)(o);
        assert_eq!(release(buffer), 0);
    }
}
