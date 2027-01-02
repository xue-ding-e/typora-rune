# 图表与数学公式

下面用一幅插画、几组公式和两张流程图演示 Markdown 的排版效果。

## 图片

![晨光下的河流与帆船](assets/river-at-dawn.png)

## 行内公式

质能方程 $E = mc^2$，欧拉恒等式 $e^{i\pi} + 1 = 0$，圆的面积 $A = \pi r^2$。

价格 `$5.00` 和 `$HOME` 这样的代码仍保持原样，不会被误认为公式。

## 独立公式

$$
\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}
$$

$$
\sum_{k=1}^{n} k = \frac{n(n+1)}{2}
$$

## 流程图

```mermaid
flowchart LR
    A[打开文档] --> B{编辑当前块}
    B -->|Ctrl+Enter| C[提交并重新渲染]
    B -->|Esc| D[保留输入并退出编辑]
    C --> E[保存文档]
```

## 时序图

```mermaid
sequenceDiagram
    participant U as 用户
    participant E as 块编辑器
    participant R as Markdown 渲染器
    U->>E: 单击段落
    U->>E: 输入文字
    E->>R: Ctrl+Enter 提交
    R-->>U: 即时排版预览
```

## 公式表格

| 名称 | 公式 | 说明 |
| --- | --- | --- |
| 二次方程求根 | $x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}$ | 判别式决定实根个数 |
| 欧拉恒等式 | $e^{i\pi} + 1 = 0$ | 连接五个基本常数 |
| 高斯积分 | $\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}$ | 概率论常用 |

> 公式由沙箱化的 LaTeX 数学引擎渲染，图表由 Rune 原生 Mermaid 引擎绘制。

把上面的公式复制到新文档中，试着修改积分上下限。

导出 HTML 或 PDF 时，如果 Mermaid 只能绘制部分语句，图下会列出未绘制的内容。行号从图表代码的第一行开始计算。无法绘制整张图时会保留代码块。
