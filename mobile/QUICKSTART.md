# EcoRight Mobile App - 快速开始指南

## 📱 功能特性

- 📷 **拍照识别**: 使用相机直接拍摄垃圾物品
- 🖼️ **相册选择**: 从手机相册选择图片
- 🤖 **AI分类**: 上传到后端获取智能分类结果
- 📊 **详细结果**: 显示物品名称、分类、垃圾桶、处理说明
- 🌐 **双语支持**: 中英文界面切换
- 📜 **历史记录**: 保存查询历史，支持离线查看
- 🎨 **统一风格**: 与Web端一致的紫色渐变主题

## 🚀 快速开始

### 方式1: 快速预览 (Expo Go)

最简单的方式，无需配置开发环境：

1. **手机安装 Expo Go**
   - Android: Google Play搜索 "Expo Go"
   - iOS: App Store搜索 "Expo Go"

2. **在电脑启动开发服务器**
   ```bash
   cd mobile/ecoright-mobile  # 从仓库根目录执行
   
   # 首次运行需要安装依赖
   npm install
   
   # 启动开发服务器
   npx expo start
   ```

3. **手机扫描二维码**
   - 用手机扫描终端显示的二维码
   - 会自动在Expo Go中打开App

### 方式2: 开发调试

**环境准备:**
```bash
# 确保安装了 Node.js 16+
node --version

# 安装 Expo CLI
npm install -g expo-cli

# 安装依赖
cd mobile/ecoright-mobile
npm install
```

**启动开发:**
```bash
# 启动所有平台
npm start

# 单独启动Android
npm run android

# 单独启动iOS (需要macOS + Xcode)
npm run ios
```

## ⚙️ 配置后端地址

编辑 `src/services/api.ts`：

```typescript
// 默认配置
const API_BASE_URL = 'http://192.168.1.100:3006';

// 如果手机和电脑在不同网络，需要改为可访问的IP
// 例如: const API_BASE_URL = 'http://你的公网IP:3006';
```

**查找可用IP:**
```bash
# 在WSL2中
hostname -I

# 在Windows PowerShell
ipconfig
```

## 📦 构建独立App

### Android APK

```bash
# 安装 EAS CLI
npm install -g eas-cli

# 登录 Expo (免费账号)
eas login

# 配置构建
eas build:configure

# 构建APK
eas build -p android --profile preview
```

构建完成后会提供下载链接，可以直接分享给朋友安装。

### iOS (需要Apple开发者账号)

```bash
# 构建iOS应用
eas build -p ios
```

## 📁 项目结构

```
mobile/ecoright-mobile/
├── src/
│   ├── App.tsx              # 主入口，导航配置
│   ├── screens/
│   │   ├── HomeScreen.tsx   # 首页：拍照/选图
│   │   ├── ResultScreen.tsx # 结果页：显示分类详情
│   │   └── HistoryScreen.tsx# 历史页：查看过往记录
│   ├── services/
│   │   └── api.ts           # API服务：连接后端
│   ├── types/
│   │   └── index.ts         # TypeScript类型定义
│   └── i18n/
│       └── index.ts         # 中英双语翻译
├── app.json                 # Expo配置
├── package.json             # 依赖管理
└── tsconfig.json           # TypeScript配置
```

## 🔧 常见问题

### 1. 网络错误无法连接后端

**问题**: 手机上显示 "Server error" 或 "Network Error"

**解决**:
1. 确保后端服务已启动
2. 确保手机和电脑在同一WiFi网络
3. 检查 `api.ts` 中的IP地址是否正确
4. 尝试用浏览器访问 `http://[IP]:3006/health` 测试

### 2. 权限被拒绝

**问题**: 无法访问相机或相册

**解决**:
- Android: 设置 → 应用 → EcoRight → 权限 → 允许相机和存储
- iOS: 设置 → Privacy → Camera/Photos → 允许EcoRight

### 3. Expo Go 扫码失败

**解决**:
1. 确保手机和电脑在同一网络
2. 手动输入URL: 在Expo Go中输入 `exp://[电脑IP]:8081`

### 4. 构建失败

**解决**:
```bash
# 清理缓存
npx expo start -c

# 重新安装依赖
rm -rf node_modules package-lock.json
npm install
```

## 🎨 界面预览

### 首页
- 紫色渐变背景
- 大大的拍照按钮
- 从相册选择按钮
- 语言切换 (EN/中文)
- 服务器状态指示

### 结果页
- 原图显示
- 分类卡片列表
- 每个卡片包含:
  - 物品名称（中英双语）
  - 分类标签（颜色区分）
  - 垃圾桶类型
  - 分类原因
  - 处理说明
  - 置信度进度条

### 历史页
- 网格布局的历史记录
- 缩略图预览
- 删除单条记录
- 清空全部历史

## 📝 自定义配置

### 修改主题色

在 `src/screens/HomeScreen.tsx` 中修改渐变颜色：
```typescript
<LinearGradient
  colors={['#667eea', '#764ba2']}  // 改为你的颜色
>
```

### 添加更多语言

在 `src/i18n/index.ts` 中添加翻译：
```typescript
const translations = {
  en: { /* 英文 */ },
  zh: { /* 中文 */ },
  ja: { /* 日文 */ },  // 添加新语言
};
```

## 🤝 调试技巧

### 查看日志
```bash
# 过滤EcoRight相关日志
npx expo start 2>&1 | grep -i ecoright

# 查看所有日志
npx expo start --log-level debug
```

### 热重载
修改代码后会自动刷新，无需重启。如果热重载失效：
- Android: 摇一摇手机 → Reload
- iOS: Cmd + R

## 📱 真机测试

### Android
1. 开启USB调试: 设置 → 开发者选项 → USB调试
2. 连接电脑，允许USB调试
3. 运行 `npm run android`

### iOS
1. 连接iPhone到Mac
2. 在Xcode中添加Apple ID
3. 选择设备运行

## 🔒 安全提示

1. 不要在公网暴露后端API（使用防火墙限制访问）
2. 定期更新依赖包
3. 不要在代码中硬编码敏感信息

## 📞 技术支持

遇到问题？
1. 查看终端错误信息
2. 检查网络连接
3. 查看Expo文档: https://docs.expo.dev
4. 查看React Native文档: https://reactnative.dev

---

**现在就开始使用吧！** 🚀
