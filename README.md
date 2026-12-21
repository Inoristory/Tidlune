# Tidlune 4.1.1

<img src="assets/Tidlune.png" width="100" alt="Tidlune">

Windows x64 桌面分区工具，支持图标整理预览、工作空间、组件、主题和布局备份。基于 [Flybrow/rust-desktop-icons](https://github.com/Flybrow/rust-desktop-icons) 1.6.0 开发，保留原作者的 [MIT 许可](LICENSE)。

## 桌面入口

正常启动后可在桌面右键菜单中新建 Tidlune 分区或文件夹映射。Windows 11 可在“显示更多选项”中查找。移动程序后，请从新位置运行一次以刷新菜单路径。

## 安装与更新

在 [Releases](https://github.com/Inoristory/Tidlune/releases/latest) 下载 ZIP 和配套的 .sha256，首次安装请完整解压。退出旧版后运行 Tidlune.exe，也可用 install.cmd 安装到当前用户目录。

首次启动会从 %LOCALAPPDATA%\SeasideNativeTrial 复制配置和分区数据至 %LOCALAPPDATA%\Tidlune。旧目录保留。请勿同时运行两个版本。

以后更新请下载更高版本的 ZIP 和 .sha256 到同一目录，退出软件，运行原目录的 update.cmd 选择 ZIP。更新工具只替换主程序，保留旧 EXE 备份。回退时先退出程序，另存新 EXE，将备份改名为 Tidlune.exe。只使用可信的发布包，SHA-256 仅验证完整性。

[构建与验证](seaside/开发说明.md) · [使用说明](seaside/使用说明.txt)
