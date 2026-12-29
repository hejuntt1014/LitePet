import { useStore } from '../store.ts';

/** 标题字体里没有的粤语字，有一个就整句换系统字体，免得粗细混在一起。npm run font 会列出缺哪些。 */
const RARE = /[冇咁咗哋啫啱啲喺嗰嚟㗎]/;

/** 特写里的大字：逐字砸下来，和舞台上的角色同时出场。 */
export function CutTitle() {
  const cut = useStore((s) => s.cut);
  if (!cut) return null;
  return (
    <div className={`cut ${cut.kind} ${cut.side > 0 ? 'left' : 'right'}`} key={cut.id} style={{ '--length': `${cut.length}ms` } as never} aria-live="assertive">
      <div className="cut-text">
        <span className="cut-name">{cut.name}</span>
        <strong>
          {[...cut.title].map((char, i) => (
            <i key={i} style={{ '--i': i } as never} data-char={char}>
              {char}
            </i>
          ))}
        </strong>
        {cut.line && <q className={RARE.test(cut.line) ? 'plain' : undefined}>{cut.line}</q>}
      </div>
      <small>点一下跳过</small>
    </div>
  );
}
