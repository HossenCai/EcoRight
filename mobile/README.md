# EcoRight Mobile App 使用指南

## ✅ 状态：已就绪

所有问题已修复，现在可以正常运行！

## 🚀 快速启动

### 1. 进入目录
```bash
cd mobile/ecoright-mobile
```

### 2. 启动开发服务器
```bash
npx expo start
```

### 3. 选择运行方式

启动后会看到菜单，按对应按键：
- **按 `w`** → Web 浏览器（最快，推荐用于快速测试）
- **按 `a`** → Android 模拟器/真机
- **按 `i`** → iOS 模拟器（仅 macOS）
- **扫描二维码** → 手机 Expo Go App

## 📱 推荐测试方式

### 方式1: Web 浏览器（最简单）
```bash
npx expo start --web
```
然后访问 http://localhost:8081

### 方式2: 手机 Expo Go
1. 手机安装 **Expo Go** App（App Store/Google Play）
2. 确保手机和电脑在同一 WiFi
3. 运行 `npx expo start`
4. 手机扫描终端显示的二维码

### 方式3: Android 模拟器
```bash
npx expo start --android
```

## ⚙️ 配置后端地址

编辑 `src/services/api.ts`：
```typescript
const API_BASE_URL = 'http://192.168.1.100:3006';
// 改为你的后端 IP 地址
```

查看你的 IP：
```bash
# WSL2 中
hostname -I

# Windows 中
ipconfig
```

## 🎨 功能预览

### Home Screen（首页）
- 📷 拍照按钮
- 🖼️ 从相册选择
- 🌐 语言切换 (EN/中文)
- 🟢 服务器状态指示

### Result Screen（结果页）
- 原图显示
- 分类结果列表
- 每个项目显示：名称、分类、垃圾桶、处理说明、置信度

### History Screen（历史页）
- 历史记录网格
- 删除单条记录
- 清空全部历史

## 📝 常见问题

### Q: 提示 "Cannot find module"?
```bash
npm install
```

### Q: 端口被占用?
```bash
npx expo start --port 19001
```

### Q: Web 模式某些功能不工作?
这是正常的，相机等功能需要真机。Web 模式用于快速预览界面。

### Q: 手机无法连接?
1. 确保手机和电脑在同一 WiFi
2. 关闭防火墙或允许 8081 端口
3. 尝试使用电脑的 IP 而不是 localhost

## 📦 构建 APK

```bash
# 安装 EAS CLI
npm install -g eas-cli

# 登录（免费）
eas login

# 构建 APK
eas build -p android --profile preview
```

## 🔧 技术栈

- React Native 0.73.2
- Expo SDK 50
- TypeScript
- React Navigation 6
- Axios

## 📁 项目结构

```
mobile/ecoright-mobile/
├── src/
│   ├── App.tsx              # 主入口
│   ├── screens/             # 页面组件
│   ├── services/api.ts      # API 服务
│   └── types/               # TypeScript 类型
├── assets/                  # 图片资源
├── app.json                 # Expo 配置
└── package.json             # 依赖
```

## 🎯 下一步

1. ✅ 启动开发服务器
2. ✅ 在 Web/手机预览
3. ✅ 配置后端 IP
4. ✅ 拍照测试分类
5. 🔄 构建 APK 分发（可选）

---

**现在就可以开始测试了！** 🎉
