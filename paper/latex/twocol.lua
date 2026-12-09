-- Two-column layout for pandoc's LaTeX writer.
-- longtable cannot be used in twocolumn mode, so tables become tabular. Captioned tables and all
-- figures span both columns (table*/figure*); uncaptioned tables stay in the column, shrunk to fit.

local function latex(blocks)
  local s = pandoc.write(pandoc.Pandoc(blocks), 'latex')
  return (s:gsub('%s+$', ''):gsub('\n\n', ' '))
end

local ALIGN = { AlignRight = 'r', AlignCenter = 'c' }

function Table(tbl)
  local cols = {}
  for i, cs in ipairs(tbl.colspecs) do
    cols[i] = ALIGN[cs[1]] or 'l'
  end
  local function row(r)
    local cells = {}
    for _, c in ipairs(r.cells) do
      cells[#cells + 1] = latex(c.contents)
    end
    return table.concat(cells, ' & ') .. ' \\\\'
  end
  local lines = { '\\begin{tabular}{' .. table.concat(cols) .. '}', '\\toprule' }
  for _, r in ipairs(tbl.head.rows) do lines[#lines + 1] = row(r) end
  lines[#lines + 1] = '\\midrule'
  for _, body in ipairs(tbl.bodies) do
    for _, r in ipairs(body.body) do lines[#lines + 1] = row(r) end
  end
  lines[#lines + 1] = '\\bottomrule'
  lines[#lines + 1] = '\\end{tabular}'
  local tab = table.concat(lines, '\n')
  local cap = tbl.caption.long
  if cap and #cap > 0 then
    return pandoc.RawBlock('latex',
      '\\begin{table*}[!t]\n\\centering\\small\n\\caption{' .. latex(cap) .. '}\n' ..
      '\\begin{adjustbox}{max width=\\textwidth}\n' .. tab .. '\n\\end{adjustbox}\n\\end{table*}')
  end
  return pandoc.RawBlock('latex',
    '\\begin{center}\\small\n\\begin{adjustbox}{max width=\\linewidth}\n' .. tab ..
    '\n\\end{adjustbox}\n\\end{center}')
end

function Figure(fig)
  local src
  fig:walk { Image = function(img) src = img.src end }
  if not src then return nil end
  return pandoc.RawBlock('latex',
    '\\begin{figure*}[!t]\n\\centering\n\\includegraphics[width=\\textwidth]{' .. src .. '}\n' ..
    '\\caption{' .. latex(fig.caption.long) .. '}\n\\end{figure*}')
end
