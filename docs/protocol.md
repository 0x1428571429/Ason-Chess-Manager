# 公开格式

任何 App 或网页都可以按这里的格式读表单、交报名、交换模板。钱永远不经过这些格式。

## 报名表单 `open-pairing.form` v1

公开报名页的链接是 `register.html#f=<base64url 的 UTF-8 JSON>`。局域网分享时同一份内容在 `form.json`。

- `format`、`version`：固定为 `open-pairing.form`、`1`
- `name`：赛事名
- `info`：可有 `startDate`、`city`、`timeControl`、`organizer`
- `fields`：只写与默认不同的项。键为 `birth`、`sex`、`federation`、`club`、`fideId`、`rating`、`title`、`contact`；值为 `hidden`、`optional`、`required`。姓名总是要填
- `questions`：主办方自己的问题，每项有 `label`、`options`（空表示填一行字）、`required`
- `fee`、`deadline`（`YYYY-MM-DD` 或 `YYYY-MM-DDTHH:MM`）：原样显示；只写日期时当天结束前都可报名；由页面和 App 检查
- `payLink`：主办方自己的收款链接，只接受 https，最长 300 字符
- `payNote`：收款说明，例如银行账户
- `venue`：会场地址，页面据此给出地图按钮
- `mapLink`：主办方指定的地图链接，只接受 https

App 一键报名：把保存的个人信息按 `fields` 的键名填入即可。

局域网报名页的接口（只在裁判开启报名时存在）：

- `GET register/form.json`：表单，另有 `signup` 字段给出名额、候补、是否截止、金额与附加项。
- `GET register/lookup?fideId=N`：公开等级分名单里的姓名、等级分、称号、协会、性别。
- `POST register`：一位棋手的 JSON（与之前相同的字段）。
- `POST register/ask`：`{"do": …}`，取值 `form`、`register`（`players` 数组，同一联系人可多人）、`status`、`change`、`confirm`、`seekers`、`seek`、`invite`、`agree`。
- 出错时返回 400 和错误码（如 `closed`、`full`、`missingField`、`busy`）。
- 状态链接 `register?s=<token>`。软件只记录金额和支付状态，不经手款项。

## 报名文字（CSV）

页面生成两行：表头和一个棋手。棋手把它发给主办方，主办方粘贴到“棋手”页，进入审核队列。

- 列：`name`、`rating`、`fide id`、`title`、`federation`、`birth`、`sex`、`club`、`contact`、`answers`、`reference`、`form`
- `answers`：JSON 对象，问题原文对应回答
- `reference`：参赛码，字母和数字，最长 12 位。有报名费时页面生成，付款时备注它
- `form`：固定为 `1`，表示这是报名而不是名单导入

## 赛事模板 `open-pairing.template` v1

一个 JSON 文件，不含棋手。俱乐部之间直接发文件即可。

- `format`、`version`：固定为 `open-pairing.template`、`1`
- `name`：模板名
- 赛制、轮数、编排选项、赛事信息、报名表单和邀请卡样式；字段以 `app/src/templates.ts` 的 `Template` 类型为准
