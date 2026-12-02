interface Props {
  rows?: number
  mobile?: boolean
}

/** P2-4 列表加载骨架态：沿用 Lumin surface-soft，无新配色。 */
export default function ListSkeleton({ rows = 5, mobile = false }: Props) {
  return (
    <div className={`list-skeleton${mobile ? ' list-skeleton-mobile' : ''}`} aria-busy="true" aria-label="正在加载">
      {Array.from({ length: rows }, (_, i) => (
        <div className="skeleton-row" key={i}>
          <span className="skeleton-block skeleton-primary" />
          <span className="skeleton-block skeleton-secondary" />
          <span className="skeleton-block skeleton-tertiary" />
        </div>
      ))}
    </div>
  )
}
