//! Compare a compute workload with and without a cross-adapter handoff.
use std::{
    ptr, slice, thread,
    time::{Duration, Instant},
};

use windows::Win32::Foundation::{CloseHandle, E_FAIL, GENERIC_ALL};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::core::{Error, Interface, PCWSTR, Result, s};

const INTEL: u32 = 0x8086;
const NVIDIA: u32 = 0x10de;
const COPY: D3D12_COMMAND_LIST_TYPE = D3D12_COMMAND_LIST_TYPE_COPY;
const COMPUTE: D3D12_COMMAND_LIST_TYPE = D3D12_COMMAND_LIST_TYPE_COMPUTE;
const UAV: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
const COPY_SOURCE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_SOURCE;
const PRIMARY_BYTES: u64 = 8 * 1024 * 1024;
const PRIMARY_PASSES: usize = 4;
const COMMON: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COMMON;

fn error(message: &str) -> Error {
    Error::new(E_FAIL, message)
}

fn device(factory: &IDXGIFactory1, vendor: u32) -> Result<ID3D12Device> {
    // SAFETY: DXGI adapter in this process and a valid out pointer.
    unsafe {
        for index in 0..32 {
            let Ok(adapter) = factory.EnumAdapters1(index) else {
                break;
            };
            let info = adapter.GetDesc1()?;
            if info.VendorId == vendor {
                let mut device = None;
                D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device)?;
                println!(
                    "adapter {vendor:04x}: {}",
                    String::from_utf16_lossy(&info.Description).trim_end_matches('\0')
                );
                return device.ok_or_else(|| error("D3D12 returned no device"));
            }
        }
        Err(error(&format!("DXGI adapter {vendor:04x} unavailable")))
    }
}

fn heap_properties(kind: D3D12_HEAP_TYPE) -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES {
        Type: kind,
        CreationNodeMask: 1,
        VisibleNodeMask: 1,
        ..Default::default()
    }
}

fn buffer_desc(bytes: u64, flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    }
}

fn buffer(
    device: &ID3D12Device,
    bytes: u64,
    kind: D3D12_HEAP_TYPE,
    state: D3D12_RESOURCE_STATES,
    flags: D3D12_RESOURCE_FLAGS,
) -> Result<ID3D12Resource> {
    // SAFETY: Resource descriptors and out pointer live through allocation.
    unsafe {
        let mut out = None;
        device.CreateCommittedResource(
            &heap_properties(kind),
            D3D12_HEAP_FLAG_NONE,
            &buffer_desc(bytes, flags),
            state,
            None,
            &mut out,
        )?;
        out.ok_or_else(|| error("D3D12 returned no committed buffer"))
    }
}

fn shared_object<T: Interface>(
    from: &ID3D12Device,
    to: &ID3D12Device,
    object: &ID3D12DeviceChild,
) -> Result<T> {
    // SAFETY: Both devices and the object remain live; the NT handle is closed after opening.
    unsafe {
        let handle = from.CreateSharedHandle(object, None, GENERIC_ALL.0, PCWSTR::null())?;
        let mut out = None;
        let opened = to.OpenSharedHandle(handle, &mut out);
        let closed = CloseHandle(handle);
        opened?;
        closed?;
        out.ok_or_else(|| error("D3D12 returned no shared object"))
    }
}

fn placed_buffer(
    device: &ID3D12Device,
    heap: &ID3D12Heap,
    desc: &D3D12_RESOURCE_DESC,
) -> Result<ID3D12Resource> {
    // SAFETY: The caller supplies the matching shared heap and aligned resource description.
    unsafe {
        let mut out = None;
        device.CreatePlacedResource(heap, 0, desc, COMMON, None, &mut out)?;
        out.ok_or_else(|| error("D3D12 returned no placed buffer"))
    }
}

struct Batch {
    queue: ID3D12CommandQueue,
    list: ID3D12CommandList,
    _allocator: ID3D12CommandAllocator,
}

impl Batch {
    fn new(
        device: &ID3D12Device,
        dst: &ID3D12Resource,
        src: &ID3D12Resource,
        bytes: u64,
    ) -> Result<Self> {
        // SAFETY: Resources outlive the recorded copy and cover the validated size.
        unsafe {
            let queue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: COPY,
                ..Default::default()
            })?;
            let allocator = device.CreateCommandAllocator(COPY)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, COPY, &allocator, None::<&ID3D12PipelineState>)?;
            list.CopyBufferRegion(dst, 0, src, 0, bytes);
            list.Close()?;
            Ok(Self {
                queue,
                list: list.cast()?,
                _allocator: allocator,
            })
        }
    }

    fn compute(
        device: &ID3D12Device,
        dst: &ID3D12Resource,
        src: &ID3D12Resource,
        scratch: &ID3D12Resource,
        (root, pipeline): (&ID3D12RootSignature, &ID3D12PipelineState),
        bytes: u64,
        passes: usize,
    ) -> Result<Self> {
        // SAFETY: The buffers outlive the list; the dispatch covers exactly the allocated range.
        unsafe {
            let queue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: COMPUTE,
                ..Default::default()
            })?;
            let allocator = device.CreateCommandAllocator(COMPUTE)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, COMPUTE, &allocator, pipeline)?;
            list.SetComputeRootSignature(root);
            list.SetComputeRootShaderResourceView(0, src.GetGPUVirtualAddress());
            list.SetComputeRootUnorderedAccessView(1, scratch.GetGPUVirtualAddress());
            for pass in 0..passes {
                if pass > 0 {
                    list.ResourceBarrier(&[crate::host::transition(scratch, COPY_SOURCE, UAV)]);
                }
                list.Dispatch((bytes / (4 * 64)) as u32, 1, 1);
                list.ResourceBarrier(&[crate::host::transition(scratch, UAV, COPY_SOURCE)]);
                list.CopyBufferRegion(dst, 0, scratch, 0, bytes);
            }
            // Buffers decay to COMMON when ExecuteCommandLists completes.
            // The next dispatch implicitly promotes scratch back to UAV.
            list.Close()?;
            Ok(Self {
                queue,
                list: list.cast()?,
                _allocator: allocator,
            })
        }
    }

    fn submit(&self) {
        // SAFETY: The batch holds the command list and allocator, and the caller fences reuse.
        unsafe {
            self.queue.ExecuteCommandLists(&[Some(self.list.clone())]);
        }
    }
}

fn wait(fence: &ID3D12Fence, value: u64) -> Result<()> {
    // SAFETY: The fence belongs to this run and stays live while polled.
    unsafe {
        let started = Instant::now();
        loop {
            let completed = fence.GetCompletedValue();
            if completed == u64::MAX {
                return Err(error("GPU device was removed while waiting"));
            }
            if completed >= value {
                return Ok(());
            }
            if started.elapsed() > Duration::from_secs(5) {
                return Err(error("GPU fence handoff timed out"));
            }
            thread::yield_now();
        }
    }
}

fn pipeline(device: &ID3D12Device) -> Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    const SOURCE: &str = r#"
#define RS "SRV(t0), UAV(u0)"
ByteAddressBuffer input : register(t0);
RWByteAddressBuffer output : register(u0);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint x = input.Load(id.x * 4);
    output.Store(id.x * 4, (x ^ id.x) * 16777619u);
}
"#;
    let shader = crate::host::compile(SOURCE, s!("main"), s!("cs_5_1"))?;
    // SAFETY: the bytecode contains the embedded root signature and lives through both calls.
    unsafe {
        let root: ID3D12RootSignature = device.CreateRootSignature(0, &shader)?;
        let compute = device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: shader.as_ptr().cast(),
                BytecodeLength: shader.len(),
            },
            ..Default::default()
        });
        let compute = compute?;
        Ok((root, compute))
    }
}

fn expected(value: u32, index: u32) -> u32 {
    (value ^ index).wrapping_mul(16_777_619)
}

/// Independent NVIDIA work with device-local buffers. The recorded command
/// list does not retain its resources, so keep them with the batch.
struct PrimaryLoad {
    batch: Batch,
    done: ID3D12Fence,
    _buffers: [ID3D12Resource; 3],
    _pipeline: (ID3D12RootSignature, ID3D12PipelineState),
}

impl PrimaryLoad {
    fn new(device: &ID3D12Device) -> Result<Self> {
        let local = |flags| {
            buffer(
                device,
                PRIMARY_BYTES,
                D3D12_HEAP_TYPE_DEFAULT,
                COMMON,
                flags,
            )
        };
        let input = local(D3D12_RESOURCE_FLAG_NONE)?;
        let scratch = local(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)?;
        let output = local(D3D12_RESOURCE_FLAG_NONE)?;
        let (root, pipeline) = pipeline(device)?;
        let batch = Batch::compute(
            device,
            &output,
            &input,
            &scratch,
            (&root, &pipeline),
            PRIMARY_BYTES,
            PRIMARY_PASSES,
        )?;
        // SAFETY: the fence belongs to this device and measures this batch alone.
        let done = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE)? };
        Ok(Self {
            batch,
            done,
            _buffers: [input, scratch, output],
            _pipeline: (root, pipeline),
        })
    }

    fn submit(&self, sample: u64) -> Result<()> {
        self.batch.submit();
        // SAFETY: the queue and fence are live and belong to the same device.
        unsafe { self.batch.queue.Signal(&self.done, sample) }
    }
}

fn measure(
    nvidia: &ID3D12Device,
    intel: Option<&ID3D12Device>,
    bytes: usize,
    concurrent: bool,
) -> Result<f64> {
    // SAFETY: Mappings are only accessed within buffer bounds; fences finish GPU work before CPU access or reuse.
    unsafe {
        let producer = intel.unwrap_or(nvidia);
        let size = bytes as u64;
        let upload = buffer(
            producer,
            size,
            D3D12_HEAP_TYPE_UPLOAD,
            D3D12_RESOURCE_STATE_GENERIC_READ,
            D3D12_RESOURCE_FLAG_NONE,
        )?;
        let readback = buffer(
            nvidia,
            size,
            D3D12_HEAP_TYPE_READBACK,
            D3D12_RESOURCE_STATE_COPY_DEST,
            D3D12_RESOURCE_FLAG_NONE,
        )?;
        let empty = D3D12_RANGE { Begin: 0, End: 0 };
        let full = D3D12_RANGE {
            Begin: 0,
            End: bytes,
        };
        let mut mapped = ptr::null_mut();
        upload.Map(0, Some(&empty), Some(&mut mapped))?;
        let mut input: Vec<u32> = (0..(bytes / 4) as u32)
            .map(|i| i.wrapping_mul(2_654_435_761))
            .collect();
        ptr::copy_nonoverlapping(input.as_ptr(), mapped.cast::<u32>(), input.len());
        upload.Unmap(0, Some(&full));

        let (source, destination, _heaps, ready, ready_remote) = if intel.is_some() {
            let desc = buffer_desc(size, D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER);
            let mut heap = None;
            producer.CreateHeap(
                &D3D12_HEAP_DESC {
                    SizeInBytes: size,
                    Properties: heap_properties(D3D12_HEAP_TYPE_DEFAULT),
                    Flags: D3D12_HEAP_FLAG_SHARED | D3D12_HEAP_FLAG_SHARED_CROSS_ADAPTER,
                    ..Default::default()
                },
                &mut heap,
            )?;
            let heap: ID3D12Heap = heap.ok_or_else(|| error("D3D12 returned no shared heap"))?;
            let remote: ID3D12Heap = shared_object(producer, nvidia, &heap)?;
            let ready: ID3D12Fence = producer.CreateFence(
                0,
                D3D12_FENCE_FLAG_SHARED | D3D12_FENCE_FLAG_SHARED_CROSS_ADAPTER,
            )?;
            let ready_remote = shared_object(producer, nvidia, &ready)?;
            (
                placed_buffer(producer, &heap, &desc)?,
                placed_buffer(nvidia, &remote, &desc)?,
                Some((heap, remote)),
                ready,
                ready_remote,
            )
        } else {
            let transfer = buffer(
                nvidia,
                size,
                D3D12_HEAP_TYPE_DEFAULT,
                COMMON,
                D3D12_RESOURCE_FLAG_NONE,
            )?;
            let ready: ID3D12Fence = nvidia.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            (transfer.clone(), transfer, None, ready.clone(), ready)
        };
        let scratch = buffer(
            producer,
            size,
            D3D12_HEAP_TYPE_DEFAULT,
            COMMON,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        )?;
        let (root, pipeline) = pipeline(producer)?;
        let push = Batch::compute(
            producer,
            &source,
            &upload,
            &scratch,
            (&root, &pipeline),
            size,
            1,
        )?;
        let pull = Batch::new(nvidia, &readback, &destination, size)?;
        let done: ID3D12Fence = nvidia.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let primary = concurrent.then(|| PrimaryLoad::new(nvidia)).transpose()?;
        let tag = D3D12_RANGE { Begin: 0, End: 4 };
        let mut times = Vec::new();
        for sample in 1..=25 {
            input[0] = sample as u32;
            upload.Map(0, Some(&empty), Some(&mut mapped))?;
            mapped.cast::<u32>().write(input[0]);
            upload.Unmap(0, Some(&tag));
            let start = Instant::now();
            if let Some(load) = &primary {
                load.submit(sample)?;
            }
            push.submit();
            push.queue.Signal(&ready, sample)?;
            pull.queue.Wait(&ready_remote, sample)?;
            pull.submit();
            pull.queue.Signal(&done, sample)?;
            wait(&done, sample)?;
            if let Some(load) = &primary {
                wait(&load.done, sample)?;
            }
            if sample > 5 {
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            readback.Map(0, Some(&tag), Some(&mut mapped))?;
            let observed = mapped.cast::<u32>().read();
            readback.Unmap(0, Some(&empty));
            if observed != expected(input[0], 0) {
                return Err(error(
                    "compute handoff returned a stale or incorrect result",
                ));
            }
        }
        readback.Map(0, Some(&full), Some(&mut mapped))?;
        let matches = slice::from_raw_parts(mapped.cast::<u32>(), input.len())
            .iter()
            .zip(input)
            .enumerate()
            .all(|(i, (&out, value))| out == expected(value, i as u32));
        readback.Unmap(0, Some(&empty));
        if !matches {
            return Err(error("readback did not match the input"));
        }
        times.sort_by(f64::total_cmp);
        Ok((times[9] + times[10]) / 2.0)
    }
}

pub fn run() -> Result<()> {
    // SAFETY: this creates a DXGI factory in the current process.
    let factory = unsafe { CreateDXGIFactory1()? };
    let nvidia = device(&factory, NVIDIA)?;
    let intel = device(&factory, INTEL)?;
    println!("Median over 20 samples, from submission through readback.");
    for concurrent in [false, true] {
        if concurrent {
            println!(
                "Concurrent with {PRIMARY_PASSES} independent 8 MiB NVIDIA compute passes; time includes both jobs."
            );
        } else {
            println!("No concurrent workload.");
        }
        for size in [64 * 1024, 1024 * 1024, 8 * 1024 * 1024] {
            let local = measure(&nvidia, None, size, concurrent)?;
            let cross = measure(&nvidia, Some(&intel), size, concurrent)?;
            println!(
                "{:>5} KiB | NVIDIA only {local:.3} ms | Intel to NVIDIA {cross:.3} ms | data verified",
                size / 1024
            );
        }
    }
    Ok(())
}
