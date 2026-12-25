// A small quadcopter of one radius, in the clay of the other bodies.
import * as THREE from "three";

export function drone(): THREE.Group {
  const g = new THREE.Group();
  const clay = new THREE.MeshStandardMaterial({ color: "#f4f4f4", roughness: 0.55, metalness: 0.05 });
  const dark = new THREE.MeshStandardMaterial({ color: "#2a2a2c", roughness: 0.6 });
  const add = (geo: THREE.BufferGeometry, mat: THREE.Material, x = 0, y = 0, z = 0, rz = 0) => {
    const m = new THREE.Mesh(geo, mat);
    m.position.set(x, y, z);
    m.rotation.z = rz;
    m.castShadow = true;
    g.add(m);
    return m;
  };
  // The hull, longer than it is wide, with the front in dark glass.
  const hull = add(new THREE.SphereGeometry(0.24, 32, 20), clay, 0, 0, 0.02);
  hull.scale.set(1.45, 0.8, 0.52);
  const eye = add(new THREE.SphereGeometry(0.1, 24, 16), dark, 0.29, 0, 0);
  eye.scale.set(0.7, 1, 0.75);
  for (const [x, y] of [
    [1, 1],
    [1, -1],
    [-1, 1],
    [-1, -1],
  ] as const) {
    const [px, py] = [x * 0.52, y * 0.52];
    const arm = add(new THREE.BoxGeometry(0.62, 0.075, 0.05), clay, px / 2, py / 2, 0.02, Math.atan2(y, x));
    arm.scale.x = 1.05;
    add(new THREE.CylinderGeometry(0.05, 0.06, 0.12, 20).rotateX(Math.PI / 2), dark, px, py, 0.05);
    const ring = add(new THREE.TorusGeometry(0.3, 0.022, 12, 48), clay, px, py, 0.06);
    ring.scale.z = 1.6;
    const blade = add(new THREE.BoxGeometry(0.54, 0.05, 0.008), dark, px, py, 0.115);
    blade.name = "blade";
  }
  return g;
}
