# 同类软件调研（2026-12-23 读取）

只读公开网页、公开手册和公开更新日志。不反编译任何程序，不复制别人的数据、界面素材或文字。

## 已核实

- chess-results.com：首页写收录超过 119.5 万场赛事；有赛事搜索（成绩、对阵、交叉表、导出 Excel）、棋手搜索、棋局下载（PGN）。首页没看到大屏功能。来源 https://chess-results.com/
- Swiss-Manager：最新 15.0.0.17（2026-12-14），Windows 桌面软件；完整版 150 欧元、轻量版 75 欧元；官网写瑞士制上限 2,000 人、团体瑞士 300 队、瑞士制 23 轮（更新日志显示 2024 年已提到 30 轮）。33 种以上界面语言。来源 https://swiss-manager.at/ 和 https://swiss-manager.at/downloadhist.aspx?lan=1
- Vega：12.1.13（2026-10-06）；支持 Dubov、Lim、Dutch（JaVaFo）、Burstein、USCF、单双循环、手工编排、生成赛事网站并 FTP 上传、多国棋协等级分报告、Baku 加速；支持 Windows、macOS、Linux、树莓派；有微软商店版；支持 TRF26 导入。团体赛是姊妹软件 Orion。来源 http://www.vegachess.com/v
- Tornelo：网页平台；在线报名与缴费、CSV 批量导入、瑞士制/循环/自定义、线上线下混合、多种等级分展示、呼叫裁判、反作弊。来源 https://www.tornelo.com/

## 没能核实

- DGT LiveChess 的版本与发布时间（没有取到官方页面）。
- Tornelo 的价格、大屏、电子棋盘、棋手自助录成绩。
- Lichess Broadcast（页面拒绝自动读取）、SwissSys、ChessManager。
- Swiss-Manager 更新日志里 2007 年 10 月以前的部分没读到；2007 年 10 月到 2016 年中只读到摘要，年份不够精确。

## 对外部分析稿的更正与补充

- “Swiss-Manager 15.0.0.17、chess-results 超过 119.5 万场、Vega 12.1.13”属实。
- 更新方向确实偏规则和裁判流程：更新日志里没有找到大屏、电子棋盘方面的功能。
- 它在 2026 年换用了 Gacrux 编排引擎并停用 JaVaFo，说明编排引擎在这类软件里是可替换部件。

## 我们的切入点

- 同样的裁判功能，免费、开源、跨平台、多语言。
- 报名到发布一条链，数据每一段都能单独导入导出，不绑定。
- 大屏、手机端查看、以棋手为中心的数据体验，是上述软件没有重点做的部分。
