//! Records a screen as an MP4 file, with what the PC plays and, when asked, the microphone. The graphics card does the work, on a thread of its own.
//! The file is written in pieces that each can be played, so one that was cut off by a crash still opens.
use std::{collections::VecDeque, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Mutex}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{core::*, Foundation::TypedEventHandler, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}}, Win32::{Foundation::*, Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::IDXGIDevice, Gdi::HMONITOR}, Media::{Audio::*, MediaFoundation::*},
    System::{Com::*, LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32}, Threading::{CreateEventW, SetEvent, WaitForSingleObject}, WinRT::{Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess}, Graphics::Capture::IGraphicsCaptureItemInterop}}, UI::{Shell::{FOLDERID_Videos, SHGetKnownFolderPath}, WindowsAndMessaging::PostMessageW}}};

const FRAME: Duration = Duration::from_micros(16_667); // 60 a second
const STILL: Duration = Duration::from_millis(500); // a screen where nothing moves gives no pictures, but the file wants one now and then
const RATE: usize = 48_000;
const LATE: usize = RATE / 20; // sound reaches us a little after it was played
/// How the last recording ended: its file, or what went wrong.
pub static DONE: Mutex<Option<std::result::Result<PathBuf, String>>> = Mutex::new(None);

pub struct Film { pub since: Instant, stop: Arc<AtomicBool>, work: Option<JoinHandle<()>> }
impl Film {
    /// `msg` comes to `hub` when the file is ready, also when it ended by itself.
    pub fn start(screen: HMONITOR, mic: bool, hub: HWND, msg: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (end, screen, hub) = (stop.clone(), screen.0 as usize, hub.0 as usize);
        let work = std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let made = (|| {
                // Editions of Windows without media parts do not have these.
                for part in [w!("mfplat.dll"), w!("mfreadwrite.dll")] { LoadLibraryExW(part, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?; }
                let mut ears: Vec<Ear> = Ear::new(true).into_iter().collect(); // a PC without speakers still has a screen
                if mic { ears.push(Ear::new(false)?); }
                let item = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(HMONITOR(screen as _))?;
                let path = place()?;
                record(&item, &path, ears, &end).map(|_| path)
            })();
            *DONE.lock().unwrap() = Some(made.map_err(|e| e.message()));
            let _ = PostMessageW(Some(HWND(hub as _)), msg, WPARAM(0), LPARAM(0));
        });
        Self { since: Instant::now(), stop, work: Some(work) }
    }
    pub fn stop(&self) { self.stop.store(true, SeqCst); }
}
/// Also when the bar ends, which waits for the end of the file.
impl Drop for Film { fn drop(&mut self) { self.stop(); if let Some(w) = self.work.take() { let _ = w.join(); } } }

unsafe fn place() -> Result<PathBuf> {
    let p = SHGetKnownFolderPath(&FOLDERID_Videos, Default::default(), None)?;
    let dir = PathBuf::from(p.to_hstring().to_os_string()).join("Gumdrop");
    CoTaskMemFree(Some(p.0 as _));
    std::fs::create_dir_all(&dir)?;
    let t = windows::Win32::System::SystemInformation::GetLocalTime();
    Ok(dir.join(format!("{}-{:02}-{:02} {:02}.{:02}.{:02}.mp4", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)))
}

/// What a device plays, or what a microphone hears, as pairs of left and right.
struct Ear { from: IAudioCaptureClient, client: IAudioClient, heard: VecDeque<[i16; 2]> }
impl Ear {
    // shortcut: it stays with the device that is the default now. Follow the default when people switch to headphones while they record.
    unsafe fn new(playing: bool) -> Result<Self> {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let client: IAudioClient = all.GetDefaultAudioEndpoint(if playing { eRender } else { eCapture }, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let kind = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, if playing { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 } | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 5_000_000, 0, &kind, None)?;
        let from = client.GetService()?;
        client.Start()?;
        Ok(Self { from, client, heard: VecDeque::new() })
    }
    /// A device that was pulled out is silent from then on.
    unsafe fn listen(&mut self) {
        while self.from.GetNextPacketSize().is_ok_and(|n| n > 0) {
            let (mut data, mut n, mut how) = (std::ptr::null_mut(), 0, 0);
            if self.from.GetBuffer(&mut data, &mut n, &mut how, None, None).is_err() { return }
            if how & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 { self.heard.extend(std::iter::repeat_n([0; 2], n as usize)); } else { self.heard.extend(std::slice::from_raw_parts(data as *const [i16; 2], n as usize)); }
            let _ = self.from.ReleaseBuffer(n);
        }
    }
}
impl Drop for Ear { fn drop(&mut self) { unsafe { let _ = self.client.Stop(); } } }
/// The next `n` pairs of all of them together. One that has nothing is silent, and one that runs ahead loses what is too old.
fn mix<'a>(all: impl Iterator<Item = &'a mut VecDeque<[i16; 2]>>, n: usize) -> Vec<[i16; 2]> {
    let mut out = vec![[0i16; 2]; n];
    for q in all {
        for (o, s) in out.iter_mut().zip(q.drain(..n.min(q.len()))) { for i in 0..2 { o[i] = o[i].saturating_add(s[i]); } }
        if q.len() > LATE * 4 { q.drain(..q.len() - LATE); }
    }
    out
}

unsafe fn kind(set: &[(GUID, u32)], long: &[(GUID, u64)], major: GUID, sub: GUID) -> Result<IMFMediaType> {
    let t = MFCreateMediaType()?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, &major)?;
    t.SetGUID(&MF_MT_SUBTYPE, &sub)?;
    for (k, v) in set { t.SetUINT32(k, *v)?; }
    for (k, v) in long { t.SetUINT64(k, *v)?; }
    Ok(t)
}
fn ticks(d: Duration) -> i64 { (d.as_nanos() / 100) as i64 }

unsafe fn record(item: &GraphicsCaptureItem, path: &Path, mut ears: Vec<Ear>, stop: &AtomicBool) -> Result<()> {
    MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
    let (mut device, mut context) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
    let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.ok_or(E_FAIL)?, context.ok_or(E_FAIL)?);
    let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    let (mut token, mut manager) = (0, None);
    MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
    let manager: IMFDXGIDeviceManager = manager.ok_or(E_FAIL)?;
    manager.ResetDevice(&device, token)?;

    let size = item.Size()?;
    let (w, h) = (size.Width as u32 & !1, size.Height as u32 & !1); // films have even sides
    let shape = [(MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64), (MF_MT_FRAME_RATE, 60 << 32 | 1), (MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)];
    let whole = (MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32);
    let sound = [(MF_MT_AUDIO_NUM_CHANNELS, 2), (MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32), (MF_MT_AUDIO_BITS_PER_SAMPLE, 16)];
    let mut how = None;
    MFCreateAttributes(&mut how, 3)?;
    let how: IMFAttributes = how.ok_or(E_FAIL)?;
    how.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
    how.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &manager)?;
    how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_FMPEG4)?;
    let to = MFCreateSinkWriterFromURL(&HSTRING::from(path), None, &how)?;
    let bits = (w as u64 * h as u64 * 6).clamp(4_000_000, 40_000_000) as u32;
    let film = to.AddStream(&kind(&[(MF_MT_AVG_BITRATE, bits), whole, (MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)], &shape, MFMediaType_Video, MFVideoFormat_H264)?)?;
    let picture = kind(&[whole], &shape, MFMediaType_Video, MFVideoFormat_ARGB32)?;
    to.SetInputMediaType(film, &picture, None)?;
    let track = to.AddStream(&kind(&[sound[0], sound[1], sound[2], (MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 20_000)], &[], MFMediaType_Audio, MFAudioFormat_AAC)?)?;
    to.SetInputMediaType(track, &kind(&[sound[0], sound[1], sound[2], (MF_MT_AUDIO_BLOCK_ALIGNMENT, 4), (MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE as u32 * 4)], &[], MFMediaType_Audio, MFAudioFormat_PCM)?, None)?;
    to.BeginWriting()?;

    // Pictures to fill. Each comes back when the encoder is done with it, and when none is free that moment is left out.
    let mut pool: Option<IMFVideoSampleAllocatorEx> = None;
    MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut pool as *mut _ as _)?;
    let pool = pool.ok_or(E_FAIL)?;
    pool.SetDirectXManager(&manager)?;
    let mut bind = None;
    MFCreateAttributes(&mut bind, 1)?;
    let bind: IMFAttributes = bind.ok_or(E_FAIL)?;
    bind.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
    pool.InitializeSampleAllocatorEx(4, 12, &bind, &picture)?;
    let part = |s: &IMFSample| -> Result<(ID3D11Texture2D, u32)> {
        let b: IMFDXGIBuffer = s.GetBufferByIndex(0)?.cast()?;
        let mut t: Option<ID3D11Texture2D> = None;
        b.GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as _)?;
        Ok((t.ok_or(E_FAIL)?, b.GetSubresourceIndex()?))
    };
    let put = |from: &ID3D11Texture2D, sub: u32, at: Duration| -> Result<Option<IMFSample>> {
        let s = match pool.AllocateSample() { Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(None), s => s? };
        let (t, n) = part(&s)?;
        // The screen can have become smaller since.
        let mut d = D3D11_TEXTURE2D_DESC::default();
        from.GetDesc(&mut d);
        context.CopySubresourceRegion(&t, n, 0, 0, 0, from, sub, Some(&D3D11_BOX { left: 0, top: 0, front: 0, right: w.min(d.Width), bottom: h.min(d.Height), back: 1 }));
        let b = s.GetBufferByIndex(0)?;
        b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
        s.SetSampleTime(ticks(at))?;
        s.SetSampleDuration(ticks(FRAME))?;
        to.WriteSample(film, &s)?;
        Ok(Some(s))
    };

    let screen: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
    let frames = Direct3D11CaptureFramePool::CreateFreeThreaded(&screen, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size)?;
    let new = Owned::new(CreateEventW(None, false, false, None)?);
    let bell = new.0 as usize;
    frames.FrameArrived(&TypedEventHandler::new(move |_, _| { let _ = SetEvent(HANDLE(bell as _)); Ok(()) }))?;
    let session = frames.CreateCaptureSession(item)?;
    let _ = session.SetIsBorderRequired(false); // older versions of Windows 11 keep the yellow line
    session.StartCapture()?;

    let begin = Instant::now();
    let (mut due, mut shown, mut said) = (Duration::ZERO, Duration::ZERO, 0);
    let (mut fresh, mut last): (Option<Direct3D11CaptureFrame>, Option<IMFSample>) = (None, None);
    let made = (|| loop {
        WaitForSingleObject(*new, 10);
        let (end, now) = (stop.load(SeqCst), begin.elapsed());
        while let Ok(f) = frames.TryGetNextFrame() { fresh = Some(f); }
        if now + FRAME / 8 >= due || end {
            if let Some(f) = fresh.take() {
                let t: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                if let Some(s) = put(&t, 0, now)? { last = Some(s); (shown, due) = (now, (due + FRAME).max(now)); }
                let _ = f.Close();
            } else if let Some(s) = last.as_ref().filter(|_| end || now - shown >= STILL) {
                let (t, n) = part(s)?;
                if let Some(s) = put(&t, n, now)? { last = Some(s); shown = now; }
            }
        }
        for e in &mut ears { e.listen(); }
        let n = ((now.as_secs_f64() * RATE as f64) as usize).saturating_sub(if end { 0 } else { LATE }).saturating_sub(said);
        if n >= RATE / 100 {
            let all = mix(ears.iter_mut().map(|e| &mut e.heard), n);
            let (b, mut p) = (MFCreateMemoryBuffer(n as u32 * 4)?, std::ptr::null_mut());
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(all.as_ptr() as *const u8, p, n * 4);
            b.Unlock()?;
            b.SetCurrentLength(n as u32 * 4)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime((said as u64 * 10_000_000 / RATE as u64) as i64)?;
            s.SetSampleDuration((n as u64 * 10_000_000 / RATE as u64) as i64)?;
            to.WriteSample(track, &s)?;
            said += n;
        }
        if end { return Ok(()) }
    })();
    let _ = session.Close();
    let _ = frames.Close();
    // What there is stays, also when something went wrong halfway.
    let done = to.Finalize();
    if last.is_none() { drop(to); let _ = std::fs::remove_file(path); return Err(made.err().unwrap_or_else(|| E_FAIL.into())) }
    made.and(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn mixes() {
        let (mut a, mut b) = (VecDeque::from(vec![[1, 2], [30_000, 3], [5, 5]]), VecDeque::from(vec![[10, 20], [30_000, 1]]));
        assert_eq!(mix([&mut a, &mut b].into_iter(), 2), [[11, 22], [i16::MAX, 4]]);
        assert_eq!((mix([&mut a, &mut b].into_iter(), 2), a.len()), (vec![[5, 5], [0, 0]], 0));
        let mut far = VecDeque::from(vec![[0; 2]; LATE * 6]);
        mix([&mut far].into_iter(), 1);
        assert_eq!(far.len(), LATE);
    }
    /// Films a small window of its own for two seconds, without sound, into the file named in GUMDROP_FILM.
    #[test] #[ignore] fn films_a_window() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let w = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!("0"), WS_POPUP, 40, 40, 321, 241, None, None, None, None).unwrap();
            let _ = ShowWindow(w, SW_SHOWNA);
            let item = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().unwrap().CreateForWindow(w).unwrap();
            let (stop, path) = (Arc::new(AtomicBool::new(false)), PathBuf::from(std::env::var("GUMDROP_FILM").unwrap()));
            let (end, to) = (stop.clone(), path.clone());
            let work = std::thread::spawn(move || record(&item, &to, vec![], &end));
            let mut m = MSG::default();
            for i in 0..100 { let _ = SetWindowTextW(w, &HSTRING::from(i.to_string())); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } std::thread::sleep(Duration::from_millis(20)); }
            stop.store(true, SeqCst);
            work.join().unwrap().unwrap();
            let _ = DestroyWindow(w);
            assert!(std::fs::metadata(path).unwrap().len() > 2000);
        }
    }
}
