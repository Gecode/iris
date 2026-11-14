export { documentation } from '../generated/documentation';

export interface DocumentationExample {
  code: string;
  language: string;
  output?: string;
  /** Site paths of the files a download command fetches. */
  downloads?: readonly string[];
}
