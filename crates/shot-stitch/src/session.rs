//! 【长图拼接】【会话管理】封装 Stitcher 完整状态、基础访问器、双轴切换与主程序交付接口

use crate::comparison::{Skip, Window, overlap_diff};
use crate::fixed_regions::FixedRegions;
use crate::long_image::LongImage;
use crate::motion_mask::MotionMask;
use crate::overlay::Mask;
use crate::profile::{Signature, compute};
use crate::{Axis, Config, Edge, PixelStorage, Stats, Status, StitchResult};
use shot_image::{Image, ImageError, ImageView};

pub struct Stitcher {
    pub(crate) config: Config,
    pub(crate) axis: Axis,
    pub(crate) axis_locked: bool,
    pub(crate) fixed_backdrop: bool,
    pub(crate) long: LongImage,
    pub(crate) last_frame: Option<Image>,
    pub(crate) mask: Option<Mask>,
    pub(crate) skip: Vec<u8>,
    pub(crate) skip_before: Vec<u8>,
    pub(crate) long_skip: Vec<u8>,
    pub(crate) early: Option<(i32, Mask)>,
    pub(crate) backed: Option<i32>,
    pub(crate) previous_cols: Signature,
    pub(crate) last_cols: Signature,
    pub(crate) fixed: FixedRegions,
    pub(crate) motion: MotionMask,
    pub(crate) last_offset: i32,
    pub(crate) best_bottom_trim: i32,
    pub(crate) best_top_trim: i32,
    pub(crate) pending_edge: Edge,
    pub(crate) growth_edge: Edge,
    pub(crate) anchor: i32,
    pub(crate) stats: Stats,
    cache: Option<(u64, Image)>,
}

impl Stitcher {
    /// 【长图拼接】【构造会话】校验配置 config 并返回初始化后的 Stitcher 或参数错误
    pub fn new(config: Config) -> Result<Self, ImageError> {
        if !config.valid() {
            return Err(ImageError::Parameter);
        }
        Ok(Self {
            config,
            axis: Axis::Vertical,
            axis_locked: false,
            fixed_backdrop: false,
            long: LongImage::default(),
            last_frame: None,
            mask: None,
            skip: Vec::new(),
            skip_before: Vec::new(),
            long_skip: Vec::new(),
            early: None,
            backed: None,
            previous_cols: Vec::new(),
            last_cols: Vec::new(),
            fixed: FixedRegions::default(),
            motion: MotionMask::default(),
            last_offset: 0,
            best_bottom_trim: 0,
            best_top_trim: 0,
            pending_edge: Edge::None,
            growth_edge: Edge::None,
            anchor: 0,
            stats: Stats::default(),
            cache: None,
        })
    }

    /// 【长图拼接】【统计查询】返回当前累计帧数、总高度与最近追加高度
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// 【长图拼接】【轴向查询】返回当前配置的滚动拼接方向
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// 【长图拼接】【锁定查询】返回拼接方向是否已因首次增长而锁定
    pub fn axis_locked(&self) -> bool {
        self.axis_locked
    }

    /// 【长图拼接】【修订号查询】返回当前长图内容的单调递增修订号
    pub fn revision(&self) -> u64 {
        self.long.revision
    }

    /// 【长图拼接】【显示尺寸】返回当前输出坐标系下的图像宽高 (width, height)
    pub fn dimensions(&self) -> (i32, i32) {
        if self.axis == Axis::Horizontal {
            (self.long.height(), self.long.width())
        } else {
            (self.long.width(), self.long.height())
        }
    }

    /// 【长图拼接】【像素存储】返回长图内部像素缓冲区的当前分配字节统计
    pub fn pixel_storage(&self) -> PixelStorage {
        PixelStorage {
            allocated_bytes: self.long.allocated_bytes(),
        }
    }

    /// 【长图拼接】【预览视图】返回按当前轴向呈现的只读像素视图，空图时返回 None
    pub fn image_view(&self) -> Option<crate::StitchedView<'_>> {
        (self.long.height() > 0).then(|| crate::StitchedView::from_long(&self.long, self.axis))
    }

    /// 【长图拼接】【所有权转交】生成最终端帧还原图像并重置当前会话释放内存，空图时返回 None
    pub fn take_image(&mut self) -> Option<crate::StitchedImage> {
        if self.long.height() == 0 {
            return None;
        }
        let image = self.long.image().ok()?;
        let axis = self.axis;
        let mut empty = Self::new(self.config).expect("existing stitch configuration is valid");
        empty.axis = axis;
        *self = empty;
        Some(crate::StitchedImage::new(image, axis))
    }

    /// 【长图拼接】【轴向切换】在尚未锁定时切换至 axis 并在存在首帧时同步转置种子图，返回是否切换成功
    pub fn set_axis(&mut self, axis: Axis) -> Result<bool, ImageError> {
        if self.axis == axis {
            return Ok(true);
        }
        if self.axis_locked {
            return Ok(false);
        }
        if self.long.height() > 0 {
            let seed = self.long.image()?.transpose()?;
            let cols = compute(&seed)?;
            self.long.reset(&seed, cols.clone())?;
            self.last_frame = Some(seed);
            self.mask = None;
            self.last_cols = cols;
            self.stats.total_height = self.long.height();
            self.stats.last_append = self.long.height();
        }
        self.axis = axis;
        self.fixed_backdrop = false;
        self.pending_edge = Edge::None;
        self.growth_edge = Edge::None;
        self.fixed.reset();
        self.motion = MotionMask::default();
        self.best_bottom_trim = 0;
        self.best_top_trim = 0;
        self.cache = None;
        Ok(true)
    }

    /// 【长图拼接】【内部借用视图】借用未转置内部长图像素视图，空图返回 None
    pub fn view(&self) -> Option<ImageView<'_>> {
        self.long.view()
    }

    /// 【长图拼接】【完整图获取】按修订号缓存并返回经端帧还原及轴向校正后的完整长图
    pub fn full_image(&mut self) -> Result<Option<Image>, ImageError> {
        if self.long.height() == 0 {
            return Ok(None);
        }
        if self
            .cache
            .as_ref()
            .is_none_or(|(revision, _)| *revision != self.long.revision)
        {
            let image = self.long.image()?;
            let image = if self.axis == Axis::Horizontal {
                image.transpose()?
            } else {
                image
            };
            self.cache = Some((self.long.revision, image));
        }
        Ok(self.cache.as_ref().map(|(_, image)| image.clone()))
    }

    /// 【长图拼接】【首帧初始化】以首帧 frame 与签名 cols 建立长图状态并返回 FirstFrame 结果
    pub(crate) fn initialize(
        &mut self,
        frame: Image,
        cols: Signature,
    ) -> Result<StitchResult, ImageError> {
        self.long.reset(&frame, cols.clone())?;
        self.fixed_backdrop = false;
        self.fixed.reset();
        self.motion = MotionMask::default();
        self.anchor = 0;
        self.last_offset = 0;
        self.best_bottom_trim = 0;
        self.best_top_trim = 0;
        self.pending_edge = Edge::None;
        self.growth_edge = Edge::None;
        let height = frame.height();
        self.stats = Stats {
            frame_count: 1,
            total_height: height,
            last_append: height,
        };
        self.remember(frame, cols, None);
        Ok(StitchResult {
            status: Status::FirstFrame,
            added: height,
            edge: Edge::None,
            position: 0,
            frame_length: height,
        })
    }

    /// 【长图拼接】【记忆上一帧】保存最新已接受帧 frame、签名 cols 与浮层掩码 mask，无返回值
    pub(crate) fn remember(&mut self, frame: Image, cols: Signature, mask: Option<Mask>) {
        self.last_frame = Some(frame);
        self.mask = mask;
        self.last_cols = cols;
    }

    /// 【长图拼接】【比对窗口】构造包含最小重叠与当前固定栏高度的比对窗口并返回
    pub(crate) fn window(&self) -> Window {
        Window {
            minimum: self.config.min_overlap,
            top: self.fixed.top(),
            bottom: self.fixed.bottom(),
        }
    }

    /// 【长图拼接】【长图差异计算】按当前运动权重与跳过掩码计算 cols 在长图 pos 处的重叠差异与重叠行数
    pub(crate) fn known_diff(
        &self,
        cols: &Signature,
        pos: i32,
        excluded: (i32, i32),
    ) -> (f32, i32) {
        overlap_diff(
            &self.long.cols,
            cols,
            pos,
            self.window(),
            excluded,
            &self.motion.weights,
            (Skip(&self.skip), Skip(&self.long_skip)),
        )
    }

    /// 【长图拼接】【可达性判断】校验候选位置 pos 距当前锚点是否不超过单步允许最大位移，返回布尔值
    pub(crate) fn reachable(&self, pos: i32, height: i32) -> bool {
        (pos - self.anchor).abs() <= height - self.config.min_overlap
    }
}
