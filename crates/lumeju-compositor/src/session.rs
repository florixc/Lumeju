//! session.rs - Backend DRM/KMS: Lumeju diretto sull'hardware vero.
//! Struttura presa da anvil 0.4.4 (udev.rs) e da Kaze (che le chiama pedida/iniciar),
//! semplificata per leggerezza: un solo output, niente VRR, niente scanout
//! diretto, niente lease/syncobj/dmabuf. In VM entra in modo sicuro.
//! Kaze e anvil sono MIT: struttura presa da loro, codice riscritto per Lumeju.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::{elementi, gestisci_input, LumejuRenderElement, State};
use smithay::backend::allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice};
use smithay::backend::allocator::Fourcc;
use smithay::backend::drm::compositor::{FrameFlags, RenderFrameError};
use smithay::backend::drm::output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements};
use smithay::backend::drm::{
    DrmAccessError, DrmDevice, DrmDeviceFd, DrmError, DrmEvent, DrmEventMetadata, DrmNode, NodeType,
};
use smithay_drm_extras::drm_scanner::{DrmScanEvent, DrmScanner};
use smithay::backend::egl::context::ContextPriority;
use smithay::backend::egl::{EGLDevice, EGLDisplay};
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::renderer::damage::Error as OutputDamageTrackerError;
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::Kind;
use smithay::desktop::utils::send_frames_surface_tree;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::multigpu::{gbm::GbmGlesBackend, GpuManager, MultiRenderer};
use smithay::backend::renderer::Color32F;
use smithay::backend::session::{libseat::LibSeatSession, Event as SessionEvent, Session};
use smithay::backend::udev::{all_gpus, primary_gpu, UdevBackend, UdevEvent};
use smithay::backend::SwapBuffersError;
use smithay::output::{Mode as WlMode, Output, PhysicalProperties};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use smithay::reexports::drm::control::{connector, crtc, ModeTypeFlags};
use smithay::reexports::drm::Device as DrmDeviceTrait;
use smithay::reexports::input::Libinput;
use smithay::reexports::rustix::fs::OFlags;
use smithay::reexports::wayland_server::{backend::GlobalId, DisplayHandle};
use smithay::utils::{DeviceFd, Logical, Point, Transform};

pub type DrmRenderer<'a> =
    MultiRenderer<'a, 'a, GbmGlesBackend<GlesRenderer, DrmDeviceFd>, GbmGlesBackend<GlesRenderer, DrmDeviceFd>>;

const FORMATOS: &[Fourcc] = &[
    Fourcc::Abgr2101010,
    Fourcc::Argb2101010,
    Fourcc::Abgr8888,
    Fourcc::Argb8888,
];
const FORMATOS_SEGUROS: &[Fourcc] = &[Fourcc::Argb8888, Fourcc::Xrgb8888, Fourcc::Abgr8888];
const TARJETAS_VIRTUALES: &[&str] = &[
    "vmwgfx", "virtio_gpu", "qxl", "bochs-drm", "bochs", "cirrus", "vboxvideo",
];

pub struct DrmBackend {
    session: LibSeatSession,
    handle: LoopHandle<'static, State>,
    dh: DisplayHandle,
    gpus: GpuManager<GbmGlesBackend<GlesRenderer, DrmDeviceFd>>,
    primary_gpu: DrmNode,
    devices: HashMap<DrmNode, DrmDeviceData>,
}

struct DrmDeviceData {
    manager: DrmOutputManager<GbmAllocator<DrmDeviceFd>, GbmDevice<DrmDeviceFd>, (), DrmDeviceFd>,
    surfaces: HashMap<crtc::Handle, DrmSurfaceData>,
    drm_scanner: DrmScanner,
    render_node: DrmNode,
    token: RegistrationToken,
    sicuro: bool,
}

struct DrmSurfaceData {
    output: Output,
    global: GlobalId,
    connector: connector::Handle,
    drm_output: DrmOutput<GbmAllocator<DrmDeviceFd>, GbmDevice<DrmDeviceFd>, (), DrmDeviceFd>,
}

/// Sessione reale se `--session`, o se non c'e' ne' WAYLAND_DISPLAY ne' DISPLAY.
pub fn richiesta() -> bool {
    std::env::args().any(|a| a == "--session")
        || (std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none())
}

pub fn avvia(
    state: &mut State,
    event_loop: &EventLoop<'static, State>,
    dh: &DisplayHandle,
) -> Result<(), String> {
    let (session, notifier) = LibSeatSession::new().map_err(|e| format!("sessione libseat: {e:?}"))?;
    let seat = session.seat();
    let primary_gpu = if let Ok(var) = std::env::var("LUMEJU_DRM_DEVICE") {
        DrmNode::from_path(var).map_err(|e| format!("LUMEJU_DRM_DEVICE: {e:?}"))?
    } else {
        primary_gpu(seat.clone())
            .map_err(|e| format!("primary_gpu: {e}"))?
            .and_then(|x| DrmNode::from_path(x).ok()?.node_with_type(NodeType::Render)?.ok())
            .unwrap_or_else(|| {
                all_gpus(seat.clone())
                    .expect("all_gpus")
                    .into_iter()
                    .find_map(|x| DrmNode::from_path(x).ok())
                    .expect("nessuna GPU DRM")
            })
    };
    println!("Lumeju DRM: GPU primaria {primary_gpu}");
    let gpus = GpuManager::new(GbmGlesBackend::with_context_priority(ContextPriority::High))
        .map_err(|e| format!("GpuManager: {e:?}"))?;

    let mut libinput =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput
        .udev_assign_seat(&seat)
        .map_err(|e| format!("libinput seat: {e:?}"))?;
    let libinput_backend = LibinputInputBackend::new(libinput.clone());

    let handle = event_loop.handle();
    let dh = dh.clone();

    // Cursore: freccia bianca con bordo nero, disegnata una volta sola in
    // state.cursor. Il bordo nero serve a vederla anche sul bianco di
    // pcmanfm e sulla barra grigia: prima era tutta bianca e sul chiaro spariva.
    {
        let mut ctx = state.cursor.render();
        ctx.draw(|pixels| {
            // Bordo nero: freccia intera
            for y in 0..16 {
                let w = 2 + y * 3 / 4;
                for x in 0..w.min(16) {
                    crate::pixel(pixels, 16, 16, x as i32, y, [0, 0, 0, 255]);
                }
            }
            // Riempimento bianco, ristretto di 1px su ogni lato
            for y in 0..15 {
                let w: i32 = 2 + y * 3 / 4;
                for x in 1..(w - 1).min(16) {
                    crate::pixel(pixels, 16, 16, x as i32, y, [255, 255, 255, 255]);
                }
            }
            crate::rect(pixels, 16, 16, 6, 12, 4, 4, [0, 0, 0, 255]);
            Result::<_, ()>::Ok(vec![smithay::utils::Rectangle::new((0, 0).into(), (16, 16).into())])
        })
        .ok();
    }
    state.drm = Some(DrmBackend {
        session,
        handle: handle.clone(),
        dh: dh.clone(),
        gpus,
        primary_gpu,
        devices: HashMap::new(),
    });

    handle
        .insert_source(libinput_backend, move |event, _, state: &mut State| {
            gestisci_input(state, event);
        })
        .map_err(|e| format!("sorgente libinput: {e:?}"))?;

    let mut libinput_sess = libinput.clone();
    handle
        .insert_source(notifier, move |event, _, state: &mut State| match event {
            SessionEvent::PauseSession => {
                println!("Lumeju DRM: sessione in pausa (cambio TTY)");
                libinput_sess.suspend();
                if let Some(drm) = state.drm.as_mut() {
                    for dev in drm.devices.values_mut() {
                        dev.manager.pause();
                    }
                }
            }
            SessionEvent::ActivateSession => {
                println!("Lumeju DRM: sessione riattivata");
                if let Err(e) = libinput_sess.resume() {
                    eprintln!("libinput resume: {e:?}");
                }
                let mut da_ridipingere = Vec::new();
                if let Some(drm) = state.drm.as_mut() {
                    for (node, dev) in drm.devices.iter_mut() {
                        if let Err(e) = dev.manager.activate(false) {
                            eprintln!("DRM activate: {e:?}");
                            continue;
                        }
                        for crtc in dev.surfaces.keys().copied() {
                            da_ridipingere.push((*node, crtc));
                        }
                    }
                }
                for (node, crtc) in da_ridipingere {
                    render_superficie(state, node, crtc);
                }
            }
        })
        .map_err(|e| format!("sorgente sessione: {e:?}"))?;

    let udev_backend = UdevBackend::new(&seat).map_err(|e| format!("udev: {e:?}"))?;
    // device_list() tira fuori (u32, &Path): converto subito in PathBuf
    // posseduti, cosi' il prestito di udev_backend finisce qui e lo
    // si puo' spostare in insert_source
    let iniziali: Vec<(u64, PathBuf)> = udev_backend
        .device_list()
        .map(|(id, p)| (id, p.to_path_buf()))
        .collect();
    handle
        .insert_source(udev_backend, move |event, _, state: &mut State| match event {
            UdevEvent::Added { device_id, path } => {
                if let Ok(node) = DrmNode::from_dev_id(device_id) {
                    if let Err(e) = device_added(state, node, &path) {
                        eprintln!("DRM device aggiunto {node}: {e}");
                    }
                }
            }
            UdevEvent::Changed { device_id } => {
                if let Ok(node) = DrmNode::from_dev_id(device_id) {
                    scansiona(state, node);
                }
            }
            UdevEvent::Removed { device_id } => {
                if let Ok(node) = DrmNode::from_dev_id(device_id) {
                    device_removed(state, node);
                }
            }
        })
        .map_err(|e| format!("sorgente udev: {e:?}"))?;

    for (device_id, path) in iniziali {
        if let Ok(node) = DrmNode::from_dev_id(device_id) {
            if let Err(e) = device_added(state, node, &path) {
                eprintln!("DRM device iniziale {node}: {e}");
            }
        }
    }
    Ok(())
}

fn device_added(state: &mut State, node: DrmNode, path: &Path) -> Result<(), String> {
    let token = {
        let drm = state.drm.as_mut().ok_or("DRM non inizializzato")?;
        let fd = drm
            .session
            .open(path, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK)
            .map_err(|e| format!("apro {path:?}: {e:?}"))?;
        let fd = DrmDeviceFd::new(DeviceFd::from(fd));
        let (drm_device, notifier) =
            DrmDevice::new(fd.clone(), true).map_err(|e| format!("DrmDevice: {e:?}"))?;
        let gbm = GbmDevice::new(fd).map_err(|e| format!("GbmDevice: {e}"))?;

        let driver = drm_device
            .get_driver()
            .map(|d| d.name().to_string_lossy().to_string())
            .unwrap_or_default()
            .to_lowercase();
        // is_software non esiste in smithay 0.4: il rendering software si
        // riconosce dal nome del driver (llvmpipe, swrast, lavapipe...)
        let por_software = driver.contains("llvmpipe")
            || driver.contains("swrast")
            || driver.contains("softpipe")
            || driver.contains("lavapipe");
        let sicuro = por_software || TARJETAS_VIRTUALES.iter().any(|v| driver.contains(v));
        println!("Lumeju DRM: device {node} driver={driver} software={por_software} sicuro={sicuro}");

        let handle = drm.handle.clone();
        let token = handle
            .insert_source(notifier, move |event, metadata, state: &mut State| match event {
                DrmEvent::VBlank(crtc) => frame_finish(state, node, crtc, metadata),
                DrmEvent::Error(e) => eprintln!("DRM errore: {e:?}"),
            })
            .map_err(|e| format!("sorgente DRM: {e:?}"))?;

        let render_node = unsafe { EGLDisplay::new(gbm.clone()).ok() }
            .and_then(|d| EGLDevice::device_for_display(&d).ok())
            .and_then(|x| x.try_get_render_node().ok().flatten())
            .unwrap_or(node);
        drm.gpus
            .as_mut()
            .add_node(render_node, gbm.clone())
            .map_err(|e| format!("add_node: {e:?}"))?;
        let mut renderer = drm
            .gpus
            .single_renderer(&render_node)
            .map_err(|e| format!("renderer: {e:?}"))?;
        let render_formats = renderer.as_mut().egl_context().dmabuf_render_formats().clone();
        let allocator =
            GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
        let formati = if sicuro { FORMATOS_SEGUROS } else { FORMATOS };
        let manager = DrmOutputManager::new(
            drm_device,
            allocator,
            gbm.clone(),
            Some(gbm),
            formati.iter().copied(),
            render_formats,
        );
        drm.devices.insert(
            node,
            DrmDeviceData {
                manager,
            surfaces: HashMap::new(),
            drm_scanner: DrmScanner::new(),
            render_node,
                token,
                sicuro,
            },
        );
        token
    };
    let _ = token;
    scansiona(state, node);
    Ok(())
}

/// Scansiona i connettori con DrmScanner (come anvil): collega i nuovi, scollega gli spariti.
fn scansiona(state: &mut State, node: DrmNode) {
    // scan_connectors torna DrmScanResult, che si itera direttamente (anvil)
    let eventi = {
        let Some(drm) = state.drm.as_mut() else { return };
        let Some(dev) = drm.devices.get_mut(&node) else { return };
        match dev.drm_scanner.scan_connectors(dev.manager.device()) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("DRM scan_connectors: {e:?}");
                return;
            }
        }
    };
    for ev in eventi {
        match ev {
            DrmScanEvent::Connected { connector, crtc: Some(crtc) } => {
                connector_connected(state, node, connector, crtc);
            }
            DrmScanEvent::Disconnected { connector, crtc: Some(crtc) } => {
                connector_disconnected(state, node, connector.handle(), crtc);
            }
            _ => {}
        }
    }
}

fn connector_connected(state: &mut State, node: DrmNode, info: connector::Info, crtc: crtc::Handle) {
    let mode_id = info
        .modes()
        .iter()
        .position(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
        .unwrap_or(0);
    if info.modes().is_empty() {
        return;
    }
    let drm_mode = info.modes()[mode_id];
    let wl_mode = WlMode::from(drm_mode);
    let (phys_w, phys_h) = info.size().unwrap_or((0, 0));
    let nome = format!("{}-{}", info.interface().as_str(), info.interface_id());
    let output = Output::new(
        nome.clone(),
        PhysicalProperties {
            size: (phys_w as i32, phys_h as i32).into(),
            subpixel: info.subpixel().into(),
            make: "Unknown".to_string(),
            model: "Unknown".to_string(),
        },
    );
    let dh = {
        let Some(drm) = state.drm.as_ref() else { return };
        drm.dh.clone()
    };
    let global = output.create_global::<State>(&dh);
    output.set_preferred(wl_mode);
    output.change_current_state(Some(wl_mode), None, None, Some((0, 0).into()));
    let vecchio = state.output.clone();
    state.space.unmap_output(&vecchio);
    state.space.map_output(&output, (0, 0));
    state.output = output.clone();

    let drm_output = {
        let Some(drm) = state.drm.as_mut() else { return };
        let Some(dev) = drm.devices.get_mut(&node) else { return };
        let mut renderer = match drm.gpus.single_renderer(&dev.render_node) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("DRM renderer: {e:?}");
                return;
            }
        };
        let device = dev.manager.device();
        let planes = match device.planes(&crtc) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("DRM piani {crtc:?}: {e:?}");
                return;
            }
        };
        match dev.manager.initialize_output::<_, LumejuRenderElement<DrmRenderer>>(
            crtc,
            drm_mode,
            &[info.handle()],
            &output,
            Some(planes),
            &mut renderer,
            &DrmOutputRenderElements::default(),
        ) {
            Ok(o) => o,
            Err(e) => {
                eprintln!("DRM initialize_output {crtc:?}: {e:?}");
                return;
            }
        }
    };
    {
        let Some(drm) = state.drm.as_mut() else { return };
        let Some(dev) = drm.devices.get_mut(&node) else { return };
        dev.surfaces.insert(
            crtc,
            DrmSurfaceData {
                output: output.clone(),
                global,
                connector: info.handle(),
                drm_output,
            },
        );
    }
    println!("DRM: output {nome} {}x{} collegato", wl_mode.size.w, wl_mode.size.h);
    render_superficie(state, node, crtc);
}

fn connector_disconnected(state: &mut State, node: DrmNode, _conn: connector::Handle, crtc: crtc::Handle) {
    let surf = {
        let Some(drm) = state.drm.as_mut() else { return };
        let Some(dev) = drm.devices.get_mut(&node) else { return };
        dev.surfaces.remove(&crtc)
    };
    if let Some(surf) = surf {
        println!("DRM: output scollegato");
        state.space.unmap_output(&surf.output);
        let dh = state.drm.as_ref().map(|d| d.dh.clone());
        if let Some(dh) = dh {
            dh.remove_global::<State>(surf.global);
        }
    }
}

fn device_removed(state: &mut State, node: DrmNode) {
    let (token, render_node) = {
        let Some(drm) = state.drm.as_mut() else { return };
        let Some(dev) = drm.devices.remove(&node) else { return };
        let mut outs = Vec::new();
        for (_, s) in dev.surfaces {
            outs.push(s.output);
        }
        for o in outs {
            state.space.unmap_output(&o);
        }
        (dev.token, dev.render_node)
    };
    let Some(drm) = state.drm.as_mut() else { return };
    drm.handle.remove(token);
    drm.gpus.as_mut().remove_node(&render_node);
}

/// VBlank: il frame e' andato a schermo, programma il prossimo dopo il 60% del frame.
fn frame_finish(
    state: &mut State,
    node: DrmNode,
    crtc: crtc::Handle,
    _metadata: &mut Option<DrmEventMetadata>,
) {
    let (schedule, delay) = {
        let Some(drm) = state.drm.as_mut() else { return };
        let Some(dev) = drm.devices.get_mut(&node) else { return };
        let Some(surf) = dev.surfaces.get_mut(&crtc) else { return };
        let frame_dur = surf
            .output
            .current_mode()
            .map(|m| Duration::from_secs_f64(1_000_000.0 / m.refresh as f64))
            .unwrap_or(Duration::from_millis(16));
        let submit = surf
            .drm_output
            .frame_submitted()
            .map_err(Into::<SwapBuffersError>::into);
        let ok = match submit {
            Ok(_) => true,
            Err(SwapBuffersError::AlreadySwapped) => true,
            Err(_) => false,
        };
        (ok, Duration::from_secs_f64(frame_dur.as_secs_f64() * 0.6))
    };
    if schedule {
        let handle = {
            let Some(drm) = state.drm.as_ref() else { return };
            drm.handle.clone()
        };
        let _ = handle.insert_source(Timer::from_duration(delay), move |_, _, st: &mut State| {
            render_superficie(st, node, crtc);
            TimeoutAction::Drop
        });
    }
}

#[allow(dead_code)]
fn render_drm(state: &mut State, node: DrmNode, crtc: Option<crtc::Handle>) {
    let crtcs: Vec<crtc::Handle> = {
        let Some(drm) = state.drm.as_ref() else { return };
        match crtc {
            Some(c) => vec![c],
            None => drm
                .devices
                .get(&node)
                .map(|d| d.surfaces.keys().copied().collect())
                .unwrap_or_default(),
        }
    };
    for c in crtcs {
        render_superficie(state, node, c);
    }
}

/// Ridisegna tutti gli output DRM. Chiamata dal moto del mouse: senza un
/// render esplicito il cursore resta fermo, perche' in DRM non c'e' un loop
/// continuo e render() in main.rs e' solo Winit.
pub fn ridisegna(state: &mut State) {
    crate::pulisci_popup(state);
    let coppie: Vec<(DrmNode, crtc::Handle)> = {
        let Some(drm) = state.drm.as_ref() else { return };
        drm.devices
            .iter()
            .flat_map(|(n, dev)| dev.surfaces.keys().map(move |c| (*n, *c)))
            .collect()
    };
    for (n, c) in coppie {
        render_superficie(state, n, c);
    }
}

fn render_superficie(state: &mut State, node: DrmNode, crtc: crtc::Handle) {
    // Output + render node, senza tenere borrow
    let (output, render_node, handle) = {
        let Some(drm) = state.drm.as_ref() else { return };
        let Some(dev) = drm.devices.get(&node) else { return };
        let Some(surf) = dev.surfaces.get(&crtc) else { return };
        (surf.output.clone(), dev.render_node, drm.handle.clone())
    };
    // Renderer: borrow su drm.gpus, campi di State separati per gli elementi
    let drm = match state.drm.as_mut() {
        Some(d) => d,
        None => return,
    };
    let mut renderer = match drm.gpus.single_renderer(&render_node) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("DRM renderer: {e:?}");
            return;
        }
    };
    let mut elements = elementi(
        &state.space,
        &mut state.titlebar,
        &mut state.titlebar_width,
        &state.font,
        &mut renderer,
        &state.shaded,
        &state.popup_list,
    );
    // Cursore disegnato da noi: in DRM nessuno lo disegna
    let loc = state
        .seat
        .get_pointer()
        .map(|p| p.current_location())
        .unwrap_or((0.0, 0.0).into());
    let cursor_el = MemoryRenderBufferRenderElement::from_buffer(
        &mut renderer,
        (loc.x, loc.y),
        &mut state.cursor,
        None,
        None,
        None,
        Kind::Unspecified,
    );
    
    // Render + queue, con borrow su drm.devices (campo diverso da gpus)
    let (rendered, reschedule) = {
        let surf = match drm.devices.get_mut(&node) {
            Some(dev) => match dev.surfaces.get_mut(&crtc) {
                Some(s) => s,
                None => return,
            },
            None => return,
        };
        let clear: Color32F = [0.1, 0.1, 0.15, 1.0].into();
        // Cursore sopra tutto: PRIMO nella lista (in Smithay il primo elemento sta sopra, come in anvil)
        if let Ok(el) = cursor_el {
            elements.insert(0, LumejuRenderElement::Memory(el));
        }
        let r = surf
            .drm_output
            .render_frame(&mut renderer, &elements, clear, FrameFlags::empty());
        let (rendered, states) = match r {
            Ok(r) => (!r.is_empty, r.states),
            Err(RenderFrameError::PrepareFrame(err)) => {
                return reschedule_err(state, node, crtc, handle, err.into());
            }
            Err(RenderFrameError::RenderFrame(OutputDamageTrackerError::Rendering(err))) => {
                return reschedule_err(state, node, crtc, handle, err.into());
            }
            Err(_) => return,
        };
        let _ = states;
        if rendered {
            match surf.drm_output.queue_frame(()) {
                Ok(()) => {}
                Err(e) => {
                    return reschedule_err(state, node, crtc, handle, e.into());
                }
            }
        }
        (rendered, !rendered)
    };
    // Frame callback: senza questo foot resta fermo al primo frame
    if rendered {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        for w in state.space.elements() {
            w.send_frame(
                &output,
                now,
                Some(Duration::from_millis(16)),
                |_, _| Some(output.clone()),
            );
        }
        // Frame callback anche ai menu: Qt non disegna il menu finche' non
        // riceve il primo frame callback. GTK disegna anche senza, Qt no.
        for (popup, _) in &state.popup_list {
            send_frames_surface_tree(
                popup.wl_surface(),
                &output,
                now,
                Some(Duration::from_millis(16)),
                |_, _| Some(output.clone()),
            );
        }
    }
    if reschedule {
        let frame_dur = output
            .current_mode()
            .map(|m| Duration::from_secs_f64(1_000_000.0 / m.refresh as f64))
            .unwrap_or(Duration::from_millis(16));
        let _ = handle.insert_source(Timer::from_duration(frame_dur), move |_, _, st: &mut State| {
            render_superficie(st, node, crtc);
            TimeoutAction::Drop
        });
    }
}

fn reschedule_err(
    state: &mut State,
    node: DrmNode,
    crtc: crtc::Handle,
    handle: LoopHandle<'static, State>,
    err: SwapBuffersError,
) {
    let reschedule = match err {
        SwapBuffersError::AlreadySwapped => false,
        SwapBuffersError::TemporaryFailure(err) => match err.downcast_ref::<DrmError>() {
            Some(DrmError::DeviceInactive) => true,
            Some(DrmError::Access(DrmAccessError { source, .. }))
                if source.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                true
            }
            _ => false,
        },
        SwapBuffersError::ContextLost(err) => match err.downcast_ref::<DrmError>() {
            Some(DrmError::TestFailed(_)) => {
                eprintln!("DRM: test frame fallito, riprovo");
                true
            }
            _ => {
                eprintln!("DRM: contesto GPU perso: {err:?}");
                false
            }
        },
    };
    if reschedule {
        let _ = handle.insert_source(Timer::from_duration(Duration::from_millis(16)), move |_, _, st: &mut State| {
            render_superficie(st, node, crtc);
            TimeoutAction::Drop
        });
    }
    let _ = state;
}

// Per uso futuro: ridipinge un device intero
#[allow(dead_code)]
fn _unused(_s: &mut State) {
    let _ = Duration::from_millis(1);
    let _ = Point::<f64, Logical>::from((0.0, 0.0));
    let _ = Transform::Normal;
}
