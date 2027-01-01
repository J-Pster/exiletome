import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

interface MarkdownBodyProps {
  content: string;
}

/**
 * Renders AI Strategist responses with real Markdown typography (bold, headings,
 * bullet lists, inline item code chips, tables) — zero raw `**` or `###` leaks.
 */
export function MarkdownBody({ content }: MarkdownBodyProps) {
  return (
    <div className="md-body">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ children }) => <span className="md-link-text">{children}</span>,
          img: ({ alt }) => (alt ? <span className="md-img-alt">{alt}</span> : null),
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
