//! True in-window optical backdrop: GPU copy of the already rendered
//! document/app layer, blur + rounded-edge refraction, then unchanged menu UI.
//! Never captures or reads the desktop. The separate existing HyperGlass
//! engine supplies a corresponding physical lens underneath the alpha scene.
use iced::{Element,Fill,Rectangle,mouse};
use iced::widget::{shader,Stack};
use iced_wgpu::{Primitive,primitive::Pipeline,wgpu,graphics::Viewport};
use iced_wgpu::wgpu::util::DeviceExt;
use std::sync::{Mutex,atomic::{AtomicU32,Ordering}};
use crate::app::Message;

#[cfg(test)] static GPU_DRAWS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)] pub fn gpu_draws()->usize{GPU_DRAWS.load(Ordering::Relaxed)}
#[cfg(test)] static QA_V7:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
#[cfg(test)] pub fn qa_v7(on:bool){QA_V7.store(on,Ordering::Relaxed);}
fn qa_legacy()->f32{#[cfg(test)] if QA_V7.load(Ordering::Relaxed){return 1.;}0.}
pub fn available()->bool {
    iced_wgpu::window::compositor::klein_popup_copy_supported()
       || (cfg!(test) && std::env::var_os("KLEIN_READER_POPUP_GPU_QA").is_some())
}

pub fn wrap<'a>(panel:Element<'a,Message>,handle:isize,scale:f32,slot:u8,enabled:bool)->Element<'a,Message>{
    if !enabled{return panel;}
    Stack::new().push(panel).push_under(shader(GlassProgram{handle,scale,slot}).width(Fill).height(Fill)).into()
}

struct GlassProgram{handle:isize,scale:f32,slot:u8}
impl shader::Program<Message> for GlassProgram{
    type State=();type Primitive=Backdrop;
    fn draw(&self,_:&(),_:mouse::Cursor,bounds:Rectangle)->Backdrop{
        #[cfg(windows)] if self.handle!=0 {
            let f=self.scale.max(0.5);let r=[bounds.x*f,bounds.y*f,bounds.width*f,bounds.height*f];
            rf_glass::set_lens(self.handle,self.slot,Some(rf_glass::LensSpec{key:self.slot as u64,rect:r,clip:r,radius:8.*f}),false);
        }
        Backdrop{scale:AtomicU32::new(self.scale.to_bits())}
    }
}

pub fn clear(handle:isize,slot:u8){#[cfg(windows)] if handle!=0 {rf_glass::set_lens(handle,slot,None,false);}}

#[derive(Debug)]
struct Backdrop{scale:AtomicU32}
pub struct OpticalPipeline{
    device:wgpu::Device,format:wgpu::TextureFormat,pipeline:wgpu::RenderPipeline,layout:wgpu::BindGroupLayout,sampler:wgpu::Sampler,
    // Two common popup sizes cached; reused in command order, no readback.
    scratch:Mutex<Vec<(u32,u32,wgpu::Texture)>>,
}
impl Pipeline for OpticalPipeline{
 fn new(device:&wgpu::Device,_:&wgpu::Queue,format:wgpu::TextureFormat)->Self{
    let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("klein optical popup layout"),entries:&[
       wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
       wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
       wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
    ]});
    let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("klein optical popup sampler"),mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,..Default::default()});
    let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("klein optical popup pipeline layout"),bind_group_layouts:&[&layout],push_constant_ranges:&[]});
    let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("klein optical blur / refraction"),source:wgpu::ShaderSource::Wgsl(include_str!("popup_glass.wgsl").into())});
    let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("klein optical popup pipeline"),layout:Some(&pl),vertex:wgpu::VertexState{module:&module,entry_point:Some("vs"),buffers:&[],compilation_options:Default::default()},fragment:Some(wgpu::FragmentState{module:&module,entry_point:Some("fs"),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),primitive:wgpu::PrimitiveState::default(),depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
    Self{device:device.clone(),format,pipeline,layout,sampler,scratch:Mutex::new(Vec::new())}
 }
}
impl Primitive for Backdrop{
 type Pipeline=OpticalPipeline;
 fn prepare(&self,_:&mut Self::Pipeline,_:&wgpu::Device,_:&wgpu::Queue,_:&Rectangle,v:&Viewport){self.scale.store(v.scale_factor().to_bits(),Ordering::Relaxed);}
 fn render(&self,p:&Self::Pipeline,encoder:&mut wgpu::CommandEncoder,target:&wgpu::TextureView,clip:&Rectangle<u32>){
    let tex=target.texture();if !tex.usage().contains(wgpu::TextureUsages::COPY_SRC)||clip.width==0||clip.height==0{return;}
    let scale=f32::from_bits(self.scale.load(Ordering::Relaxed)).clamp(0.5,4.0);let pad=(68.*scale).ceil() as u32;
    let x=clip.x.saturating_sub(pad);let y=clip.y.saturating_sub(pad);
    let w=(clip.x+clip.width+pad).min(tex.width())-x;let h=(clip.y+clip.height+pad).min(tex.height())-y;
    if w==0||h==0{return;}
    let scratch={let mut list=p.scratch.lock().unwrap();if let Some(e)=list.iter().find(|e|e.0==w&&e.1==h){e.2.clone()}else{
      let t=p.device.create_texture(&wgpu::TextureDescriptor{label:Some("klein popup local scene copy"),size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:p.format,usage:wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});if list.len()>=4{list.remove(0);}list.push((w,h,t.clone()));t}};
    encoder.copy_texture_to_texture(wgpu::TexelCopyTextureInfo{texture:tex,mip_level:0,origin:wgpu::Origin3d{x,y,z:0},aspect:wgpu::TextureAspect::All},scratch.as_image_copy(),wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
    let mut u=Vec::with_capacity(48);for v in [clip.x as f32,clip.y as f32,clip.width as f32,clip.height as f32,x as f32,y as f32,w as f32,h as f32,scale,qa_legacy(),0.,0.]{u.extend_from_slice(&v.to_ne_bytes());}
    let uniform=p.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("klein popup geometry"),contents:&u,usage:wgpu::BufferUsages::UNIFORM});
    let view=scratch.create_view(&Default::default());let bind=p.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("klein popup backdrop"),layout:&p.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&view)},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Sampler(&p.sampler)},wgpu::BindGroupEntry{binding:2,resource:uniform.as_entire_binding()}]});
    let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("klein popup local optical pass"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:target,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
    pass.set_pipeline(&p.pipeline);pass.set_bind_group(0,&bind,&[]);pass.set_viewport(clip.x as f32,clip.y as f32,clip.width as f32,clip.height as f32,0.,1.);pass.set_scissor_rect(clip.x,clip.y,clip.width,clip.height);pass.draw(0..3,0..1);
    #[cfg(test)] GPU_DRAWS.fetch_add(1,Ordering::Relaxed);
 }
}
