import * as pdfjs from 'pdfjs-dist';
import worker from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import 'pdfjs-dist/web/pdf_viewer.css';
pdfjs.GlobalWorkerOptions.workerSrc = worker;
export const pdf = Object.assign({}, pdfjs, { opts: { isEvalSupported: false } }) as any;
