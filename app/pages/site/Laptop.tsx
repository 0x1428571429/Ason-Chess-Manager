import { LaptopMockup } from 'react-3d-mockups';

/** A MacBook Pro 14" modelled to its real size, running `src` on its screen.
 *  The screen is for looking: dragging anywhere turns the machine. */
export default function Laptop({ src }: { src: string }) {
  return (
    <LaptopMockup variant="pro14" color="#8e9196" camera={{ position: [0, 0.6, 5.2], fov: 40 }}>
      <iframe src={src} title="Ason Chess Manager" style={{ width: '100%', height: '100%', border: 0 }} />
    </LaptopMockup>
  );
}
