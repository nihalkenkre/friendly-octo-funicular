use ash::vk;

struct PushConstantRange {
    pub image_width: u32,
    pub image_height: u32,
    pub image_count: u32,
}

struct ComputePipelineData {
    buffer: vk::Buffer,
    desc_set_layout: vk::DescriptorSetLayout,
    pipeline_layout: vk::PipelineLayout,
    desc_set_layout_size: vk::DeviceSize,
    desc_binding_offsets: [u64; 3],
}

pub struct AddImages {
    pipeline: vk::Pipeline,
    compute_pipeline_data: ComputePipelineData,

    max_color_targets: u8,
}

impl AddImages {
    pub fn create() -> Self {}

    pub fn execute(&self) {}

    pub fn destroy(self) {}
}
