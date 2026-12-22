import * as THREE from './vendor/three.module.min.js';
import { SOCKETS, PARTS } from './catalog.js';

function createBeveledPlate(pts, depth, bevel = 0.025) {
  const shape = new THREE.Shape();
  shape.moveTo(pts[0][0], pts[0][1]);
  for (let i = 1; i < pts.length; i++) shape.lineTo(pts[i][0], pts[i][1]);
  shape.closePath();
  const geo = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: true,
    bevelThickness: bevel,
    bevelSize: bevel,
    bevelSegments: 2,
  });
  geo.center();
  return geo;
}

function createGearGeometry(innerR, outerR, teeth, depth) {
  const shape = new THREE.Shape();
  const step = (Math.PI * 2) / teeth;
  for (let i = 0; i < teeth; i++) {
    const a0 = i * step;
    const a1 = a0 + step * 0.22;
    const a2 = a0 + step * 0.32;
    const a3 = a0 + step * 0.68;
    const a4 = a0 + step * 0.78;
    const pts = [
      [Math.cos(a0) * innerR, Math.sin(a0) * innerR],
      [Math.cos(a1) * innerR, Math.sin(a1) * innerR],
      [Math.cos(a2) * outerR, Math.sin(a2) * outerR],
      [Math.cos(a3) * outerR, Math.sin(a3) * outerR],
      [Math.cos(a4) * innerR, Math.sin(a4) * innerR],
    ];
    if (i === 0) shape.moveTo(pts[0][0], pts[0][1]);
    for (let p = 0; p < pts.length; p++) shape.lineTo(pts[p][0], pts[p][1]);
  }
  shape.closePath();
  const hole = new THREE.Path();
  hole.absarc(0, 0, innerR * 0.66, 0, Math.PI * 2, true);
  shape.holes.push(hole);
  const geo = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: true,
    bevelThickness: 0.015,
    bevelSize: 0.015,
    bevelSegments: 2,
  });
  geo.center();
  return geo;
}

export class MohistWorkshopScene {
  constructor(container, { onSelectSocket, onHoverSocket }) {
    this.container = container;
    this.onSelectSocket = onSelectSocket;
    this.onHoverSocket = onHoverSocket;

    this.explodeTarget = 0;
    this.explodeCurrent = 0;
    this.autoOrbit = false;
    this.showSatellites = true;
    this.selectedSocketId = null;
    this.hoveredSocketId = null;
    this.installedIds = new Set();
    this.clock = new THREE.Clock();

    // Camera spherical orbit state
    this.orbit = {
      theta: 0.55,
      phi: 1.18,
      radius: 7.4,
      targetTheta: 0.55,
      targetPhi: 1.18,
      targetRadius: 7.4,
      lookAt: new THREE.Vector3(0, 0.55, 0),
      targetLookAt: new THREE.Vector3(0, 0.55, 0),
      dragging: false,
      moved: false,
      lastX: 0,
      lastY: 0,
    };

    // Animated registries
    this.socketGroups = new Map();
    this.partMeshes = new Map(); // partId -> { group, animProgress, targetVisible, basePos, offset }
    this.guideLines = new Map();
    this.spinners = [];
    this.pulses = [];
    this.pickables = [];

    this._initRenderer();
    this._initEnvironment();
    this._initMaterials();
    this._initLights();
    this._buildStage();
    this._buildChassis();
    this._buildSocketsAndParts();
    this._buildSatellites();
    this._bindEvents();
    this._animate();
  }

  _initRenderer() {
    this.scene = new THREE.Scene();
    this.scene.fog = new THREE.FogExp2(0x080c11, 0.042);

    const w = Math.max(this.container.clientWidth, 320);
    const h = Math.max(this.container.clientHeight, 240);
    this.camera = new THREE.PerspectiveCamera(40, w / h, 0.1, 80);

    this.renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: 'high-performance',
    });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.renderer.setSize(w, h, false);
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.38;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.container.appendChild(this.renderer.domElement);

    this.raycaster = new THREE.Raycaster();
    this.pointer = new THREE.Vector2();
  }

  _initEnvironment() {
    // Procedural studio light-box environment for crisp PBR metallic reflections
    const pmrem = new THREE.PMREMGenerator(this.renderer);
    const envScene = new THREE.Scene();
    envScene.background = new THREE.Color(0x1a222c);

    const addPanel = (color, intensity, pos, scale) => {
      const m = new THREE.Mesh(
        new THREE.PlaneGeometry(1, 1),
        new THREE.MeshBasicMaterial({ color, side: THREE.DoubleSide })
      );
      m.material.color.multiplyScalar(intensity);
      m.position.set(...pos);
      m.scale.set(...scale);
      m.lookAt(0, 0, 0);
      envScene.add(m);
    };
    addPanel(0xfff4e0, 2.8, [0, 8, 4], [10, 6, 1]);
    addPanel(0x6ee7d8, 2.2, [-8, 3, -3], [6, 6, 1]);
    addPanel(0x93c5fd, 2.0, [8, 4, -2], [6, 6, 1]);
    addPanel(0xffe4b5, 1.4, [0, -6, 6], [10, 4, 1]);

    this.envRT = pmrem.fromScene(envScene, 0.04);
    this.scene.environment = this.envRT.texture;
    pmrem.dispose();
  }

  _initMaterials() {
    this.mats = {
      chassis: new THREE.MeshStandardMaterial({
        color: 0x1b2128,
        metalness: 0.78,
        roughness: 0.34,
      }),
      chassisDark: new THREE.MeshStandardMaterial({
        color: 0x26313d,
        metalness: 0.55,
        roughness: 0.42,
      }),
      trim: new THREE.MeshStandardMaterial({
        color: 0xc89b54,
        metalness: 0.9,
        roughness: 0.24,
      }),
      accent: new THREE.MeshStandardMaterial({
        color: 0x2dd4bf,
        emissive: 0x2dd4bf,
        emissiveIntensity: 1.4,
        metalness: 0.3,
        roughness: 0.2,
      }),
      secondary: new THREE.MeshStandardMaterial({
        color: 0xe6b86a,
        emissive: 0xe6b86a,
        emissiveIntensity: 0.85,
        metalness: 0.4,
        roughness: 0.25,
      }),
      glass: new THREE.MeshPhysicalMaterial({
        color: 0x2dd4bf,
        emissive: 0x115e59,
        emissiveIntensity: 0.35,
        metalness: 0.1,
        roughness: 0.12,
        transparent: true,
        opacity: 0.36,
        side: THREE.DoubleSide,
      }),
      wire: new THREE.MeshBasicMaterial({
        color: 0x2dd4bf,
        wireframe: true,
        transparent: true,
        opacity: 0.28,
      }),
      floor: new THREE.MeshStandardMaterial({
        color: 0x0b1016,
        metalness: 0.45,
        roughness: 0.72,
      }),
      guide: new THREE.LineDashedMaterial({
        color: 0x2dd4bf,
        dashSize: 0.14,
        gapSize: 0.1,
        transparent: true,
        opacity: 0.0,
      }),
    };
  }

  _initLights() {
    this.ambientLight = new THREE.HemisphereLight(0xf0f8ff, 0x2a3442, 1.55);
    this.scene.add(this.ambientLight);

    this.keyLight = new THREE.DirectionalLight(0xfff0d6, 2.8);
    this.keyLight.position.set(5.5, 8.5, 6.2);
    this.keyLight.castShadow = true;
    this.keyLight.shadow.mapSize.set(1024, 1024);
    this.scene.add(this.keyLight);

    // Front fill light so chassis chest/arms/head details stay crisp
    this.frontFillLight = new THREE.DirectionalLight(0xdceaff, 1.35);
    this.frontFillLight.position.set(-2.5, 3.2, 6.5);
    this.scene.add(this.frontFillLight);

    this.rimLight = new THREE.PointLight(0x2dd4bf, 5.2, 20, 1.4);
    this.rimLight.position.set(-4.2, 3.2, -3.5);
    this.scene.add(this.rimLight);

    this.fillLight = new THREE.PointLight(0x7aa8d6, 3.8, 18, 1.3);
    this.fillLight.position.set(4.5, 1.8, -2.5);
    this.scene.add(this.fillLight);

    this.coreLight = new THREE.PointLight(0x2dd4bf, 3.6, 9, 1.7);
    this.coreLight.position.set(0, 0.55, 0.6);
    this.scene.add(this.coreLight);
  }

  _buildStage() {
    this.stageGroup = new THREE.Group();
    this.scene.add(this.stageGroup);

    // Pedestal smooth circular tiers (高细分圆形展台)
    const tier1 = new THREE.Mesh(
      new THREE.CylinderGeometry(3.2, 3.5, 0.22, 48),
      this.mats.floor
    );
    tier1.position.y = -1.78;
    tier1.receiveShadow = true;
    this.stageGroup.add(tier1);

    const tier2 = new THREE.Mesh(
      new THREE.CylinderGeometry(2.35, 2.55, 0.18, 48),
      this.mats.chassisDark
    );
    tier2.position.y = -1.58;
    tier2.receiveShadow = true;
    this.stageGroup.add(tier2);

    // Bronze trim ring on pedestal
    const trimRing = new THREE.Mesh(
      new THREE.TorusGeometry(2.48, 0.035, 16, 64),
      this.mats.trim
    );
    trimRing.rotation.x = Math.PI / 2;
    trimRing.position.y = -1.48;
    this.stageGroup.add(trimRing);

    // Glowing holographic outer dial
    const dialRing = new THREE.Mesh(
      new THREE.RingGeometry(2.82, 2.88, 64),
      new THREE.MeshBasicMaterial({
        color: 0x2dd4bf,
        transparent: true,
        opacity: 0.45,
        side: THREE.DoubleSide,
      })
    );
    dialRing.rotation.x = -Math.PI / 2;
    dialRing.position.y = -1.65;
    this.dialRing = dialRing;
    this.stageGroup.add(dialRing);

    // Slow rotating flat bronze gear under chassis + interlocking pinion
    const baseGear = new THREE.Mesh(
      createGearGeometry(1.45, 1.72, 16, 0.06),
      this.mats.trim
    );
    baseGear.rotation.x = Math.PI / 2;
    baseGear.position.y = -1.44;
    this.stageGroup.add(baseGear);
    this.spinners.push({ obj: baseGear, axis: 'z', speed: 0.14 });

    const pinionGear = new THREE.Mesh(
      createGearGeometry(0.32, 0.48, 10, 0.07),
      this.mats.trim
    );
    pinionGear.rotation.x = Math.PI / 2;
    pinionGear.position.set(1.98, -1.44, 0.45);
    this.stageGroup.add(pinionGear);
    this.spinners.push({ obj: pinionGear, axis: 'z', speed: -0.224 });

    // 8 Bronze mortise rivets around the octagonal pedestal
    for (let i = 0; i < 8; i++) {
      const a = (i * Math.PI) / 4 + Math.PI / 8;
      const rivet = new THREE.Mesh(
        new THREE.CylinderGeometry(0.065, 0.08, 0.08, 6),
        this.mats.trim
      );
      rivet.position.set(Math.cos(a) * 2.26, -1.45, Math.sin(a) * 2.26);
      this.stageGroup.add(rivet);
    }

    // Subtle floor grid
    this.gridHelper = new THREE.GridHelper(22, 28, 0x2dd4bf, 0x24303a);
    this.gridHelper.position.y = -1.89;
    this.gridHelper.material.transparent = true;
    this.gridHelper.material.opacity = 0.25;
    this.stageGroup.add(this.gridHelper);

    // Floating Mohist energy sparks
    const count = 90;
    const pos = new Float32Array(count * 3);
    for (let i = 0; i < count; i++) {
      const r = 1.6 + Math.random() * 4.5;
      const a = Math.random() * Math.PI * 2;
      pos[i * 3] = Math.cos(a) * r;
      pos[i * 3 + 1] = -1.3 + Math.random() * 4.6;
      pos[i * 3 + 2] = Math.sin(a) * r;
    }
    const pGeo = new THREE.BufferGeometry();
    pGeo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    this.particleMat = new THREE.PointsMaterial({
      color: 0x2dd4bf,
      size: 0.045,
      transparent: true,
      opacity: 0.55,
    });
    this.particles = new THREE.Points(pGeo, this.particleMat);
    this.stageGroup.add(this.particles);
  }

  _buildChassis() {
    // Central Mohist Automaton Chassis (墨家机关虎核体底座)
    this.mechaRoot = new THREE.Group();
    this.scene.add(this.mechaRoot);

    // Lower spine & hip column
    const waist = new THREE.Mesh(
      new THREE.CylinderGeometry(0.56, 0.72, 0.75, 32),
      this.mats.chassisDark
    );
    waist.position.y = -0.78;
    waist.castShadow = true;
    this.mechaRoot.add(waist);

    // Three mechanical stabilizer struts anchoring chassis to pedestal
    for (let i = 0; i < 3; i++) {
      const angle = (i * Math.PI * 2) / 3 + Math.PI / 6;
      const strut = new THREE.Mesh(
        new THREE.BoxGeometry(0.16, 0.95, 0.24),
        this.mats.chassis
      );
      strut.position.set(Math.cos(angle) * 0.88, -1.06, Math.sin(angle) * 0.88);
      strut.rotation.y = -angle;
      strut.rotation.z = 0.42;
      this.mechaRoot.add(strut);

      const joint = new THREE.Mesh(
        new THREE.CylinderGeometry(0.11, 0.11, 0.28, 12),
        this.mats.trim
      );
      joint.rotation.x = Math.PI / 2;
      joint.position.set(Math.cos(angle) * 0.65, -0.78, Math.sin(angle) * 0.65);
      this.mechaRoot.add(joint);
    }

    // Main armored torso with smooth waist-to-chest taper
    const torso = new THREE.Mesh(
      new THREE.CylinderGeometry(0.96, 0.64, 1.38, 36),
      this.mats.chassis
    );
    torso.position.y = 0.26;
    torso.castShadow = true;
    this.mechaRoot.add(torso);

    // Layered beveled chest armor plates (带倒角多边形分体胸甲)
    const chestPlateGeo = createBeveledPlate(
      [
        [-0.28, -0.36],
        [0.18, -0.3],
        [0.32, 0.12],
        [0.24, 0.38],
        [-0.22, 0.34],
        [-0.32, 0.02],
      ],
      0.14,
      0.03
    );
    const abdomenPlateGeo = createBeveledPlate(
      [
        [-0.42, -0.14],
        [0.42, -0.14],
        [0.32, 0.14],
        [-0.32, 0.14],
      ],
      0.12,
      0.022
    );
    for (let row = 0; row < 2; row++) {
      const ab = new THREE.Mesh(abdomenPlateGeo, this.mats.chassisDark);
      ab.position.set(0, -0.22 - row * 0.24, 0.64 - row * 0.04);
      ab.rotation.x = 0.12;
      this.mechaRoot.add(ab);
    }

    [-1, 1].forEach((side) => {
      const breastPlate = new THREE.Mesh(chestPlateGeo, this.mats.chassis);
      breastPlate.position.set(side * 0.48, 0.38, 0.68);
      breastPlate.rotation.y = side * -0.32;
      breastPlate.rotation.x = -0.14;
      breastPlate.scale.x = side;
      breastPlate.castShadow = true;
      this.mechaRoot.add(breastPlate);

      // Bronze chamfered trim strips on chest
      const trimStrip = new THREE.Mesh(
        createBeveledPlate(
          [
            [-0.16, -0.04],
            [0.18, 0.02],
            [0.16, 0.08],
            [-0.18, 0.02],
          ],
          0.05,
          0.012
        ),
        this.mats.trim
      );
      trimStrip.position.set(side * 0.48, 0.56, 0.78);
      trimStrip.rotation.y = side * -0.32;
      trimStrip.scale.x = side;
      this.mechaRoot.add(trimStrip);

      // Cooling louver vents on torso flanks (侧腹斜向散热格栅)
      for (let v = 0; v < 3; v++) {
        const vent = new THREE.Mesh(
          createBeveledPlate(
            [
              [-0.16, -0.04],
              [0.16, -0.04],
              [0.12, 0.05],
              [-0.12, 0.05],
            ],
            0.08,
            0.01
          ),
          this.mats.trim
        );
        vent.position.set(side * 0.88, 0.02 + v * 0.18, 0.18);
        vent.rotation.y = side * Math.PI / 2;
        vent.rotation.x = 0.28;
        this.mechaRoot.add(vent);
      }
    });

    // Bronze mortise-and-tenon chest ribs (榫卯青铜棱骨)
    for (let i = 0; i < 4; i++) {
      const angle = (i * Math.PI) / 2 + Math.PI / 4;
      const rib = new THREE.Mesh(
        new THREE.CylinderGeometry(0.06, 0.08, 1.32, 6),
        this.mats.trim
      );
      rib.position.set(Math.cos(angle) * 0.86, 0.26, Math.sin(angle) * 0.86);
      rib.rotation.y = -angle;
      this.mechaRoot.add(rib);
    }

    // Shoulder yoke & layered multi-wing pauldrons (多段式斜角肩甲)
    const yoke = new THREE.Mesh(
      createBeveledPlate(
        [
          [-1.15, -0.14],
          [1.15, -0.14],
          [0.95, 0.18],
          [-0.95, 0.18],
        ],
        0.64,
        0.04
      ),
      this.mats.chassis
    );
    yoke.position.y = 0.88;
    yoke.castShadow = true;
    this.mechaRoot.add(yoke);

    const pauldronGeo = createBeveledPlate(
      [
        [-0.36, -0.12],
        [0.24, -0.18],
        [0.4, 0.06],
        [0.14, 0.22],
        [-0.28, 0.16],
      ],
      0.76,
      0.03
    );

    [-1, 1].forEach((side) => {
      const pauldronCap = new THREE.Mesh(pauldronGeo, this.mats.trim);
      pauldronCap.position.set(side * 1.18, 1.06, 0);
      pauldronCap.rotation.z = -side * 0.24;
      pauldronCap.scale.x = side;
      this.mechaRoot.add(pauldronCap);

      const subWing = new THREE.Mesh(pauldronGeo, this.mats.chassisDark);
      subWing.position.set(side * 1.28, 0.84, 0);
      subWing.rotation.z = -side * 0.42;
      subWing.scale.set(side * 0.78, 0.72, 0.88);
      this.mechaRoot.add(subWing);

      // Energy conduit tubes from chest core to left/right arm sockets
      const curve = new THREE.CatmullRomCurve3([
        new THREE.Vector3(side * 0.42, 0.32, 0.72),
        new THREE.Vector3(side * 0.92, 0.62, 0.48),
        new THREE.Vector3(side * 1.35, 0.72, 0.08),
      ]);
      const tube = new THREE.Mesh(
        new THREE.TubeGeometry(curve, 16, 0.032, 8, false),
        this.mats.accent
      );
      this.mechaRoot.add(tube);
    });

    const collar = new THREE.Mesh(
      new THREE.TorusGeometry(0.62, 0.055, 16, 48),
      this.mats.trim
    );
    collar.rotation.x = Math.PI / 2;
    collar.position.y = 1.08;
    this.mechaRoot.add(collar);

    // Neck hydraulic pistons (颈部双液压杆)
    [-0.22, 0.22].forEach((x) => {
      const piston = new THREE.Mesh(
        new THREE.CylinderGeometry(0.055, 0.07, 0.36, 24),
        this.mats.trim
      );
      piston.position.set(x, 1.22, -0.05);
      this.mechaRoot.add(piston);
    });

    // Sculpted Mohist Tiger Head Crest (多边形斜角机甲虎首)
    const headBase = new THREE.Mesh(
      createBeveledPlate(
        [
          [-0.3, -0.22],
          [0.3, -0.22],
          [0.36, 0.08],
          [0.2, 0.28],
          [-0.2, 0.28],
          [-0.36, 0.08],
        ],
        0.64,
        0.04
      ),
      this.mats.chassis
    );
    headBase.position.set(0, 1.56, 0.06);
    headBase.castShadow = true;
    this.mechaRoot.add(headBase);

    const snout = new THREE.Mesh(
      createBeveledPlate(
        [
          [-0.18, -0.11],
          [0.18, -0.11],
          [0.14, 0.1],
          [-0.14, 0.1],
        ],
        0.28,
        0.025
      ),
      this.mats.chassisDark
    );
    snout.position.set(0, 1.44, 0.44);
    this.mechaRoot.add(snout);

    const foreheadCrest = new THREE.Mesh(
      createBeveledPlate(
        [
          [-0.08, -0.14],
          [0.08, -0.14],
          [0.04, 0.18],
          [-0.04, 0.18],
        ],
        0.1,
        0.018
      ),
      this.mats.trim
    );
    foreheadCrest.position.set(0, 1.74, 0.41);
    foreheadCrest.rotation.x = -0.25;
    this.mechaRoot.add(foreheadCrest);

    // Mechanical tiger eyes + angled brow blades
    [-1, 1].forEach((side) => {
      const brow = new THREE.Mesh(
        createBeveledPlate(
          [
            [-0.13, -0.03],
            [0.13, -0.01],
            [0.11, 0.04],
            [-0.11, 0.03],
          ],
          0.14,
          0.012
        ),
        this.mats.trim
      );
      brow.position.set(side * 0.2, 1.66, 0.42);
      brow.rotation.z = -side * 0.24;
      brow.scale.x = side;
      this.mechaRoot.add(brow);

      const eye = new THREE.Mesh(
        createBeveledPlate(
          [
            [-0.07, -0.022],
            [0.08, -0.01],
            [0.06, 0.025],
            [-0.06, 0.018],
          ],
          0.05,
          0.008
        ),
        this.mats.accent
      );
      eye.position.set(side * 0.18, 1.58, 0.42);
      eye.rotation.z = -side * 0.18;
      eye.scale.x = side;
      this.mechaRoot.add(eye);
    });

    // Mechanical tiger ears (斜角青铜虎耳)
    [-1, 1].forEach((side) => {
      const ear = new THREE.Mesh(
        new THREE.ConeGeometry(0.14, 0.36, 4),
        this.mats.trim
      );
      ear.position.set(side * 0.34, 1.96, 0.02);
      ear.rotation.z = -side * 0.32;
      ear.rotation.y = side * 0.2;
      this.mechaRoot.add(ear);
    });

    // Recessed chest engine chamber bezel
    const bezel = new THREE.Mesh(
      new THREE.TorusGeometry(0.46, 0.06, 16, 48),
      this.mats.trim
    );
    bezel.position.set(0, 0.32, 0.88);
    this.mechaRoot.add(bezel);
  }

  _registerPickable(obj, socketId) {
    obj.traverse((child) => {
      if (child.isMesh) {
        child.userData.socketId = socketId;
        this.pickables.push(child);
      }
    });
  }

  _buildSocketsAndParts() {
    for (const socket of SOCKETS) {
      const sGroup = new THREE.Group();
      sGroup.userData.socketId = socket.id;
      sGroup.userData.explodeDir = new THREE.Vector3(...socket.explodeDir);
      this.mechaRoot.add(sGroup);
      this.socketGroups.set(socket.id, sGroup);

      // Dashed guide line connecting chassis center to exploded socket
      const lineGeo = new THREE.BufferGeometry().setFromPoints([
        new THREE.Vector3(0, 0.45, 0),
        new THREE.Vector3(...socket.explodeDir),
      ]);
      const line = new THREE.Line(lineGeo, this.mats.guide.clone());
      line.computeLineDistances();
      this.mechaRoot.add(line);
      this.guideLines.set(socket.id, line);

      // Socket anchor beacon (visible even when socket has no parts)
      const beacon = new THREE.Mesh(
        new THREE.OctahedronGeometry(0.09, 0),
        this.mats.secondary
      );
      beacon.position.copy(this._socketAnchorPosition(socket.id));
      sGroup.add(beacon);
      this._registerPickable(beacon, socket.id);
    }

    for (const part of PARTS) {
      const sGroup = this.socketGroups.get(part.socket);
      const { group, offset } = this._createPartMesh(part);
      const basePos = group.position.clone();
      sGroup.add(group);
      this._registerPickable(group, part.socket);

      this.partMeshes.set(part.id, {
        part,
        group,
        basePos,
        slideOffset: offset,
        anim: part.defaultInstalled ? 1 : 0,
        target: part.defaultInstalled ? 1 : 0,
      });
    }
  }

  _socketAnchorPosition(socketId) {
    switch (socketId) {
      case 'core.engine': return new THREE.Vector3(0, 0.32, 0.92);
      case 'core.brain': return new THREE.Vector3(0, 1.56, 0);
      case 'sensor.eye': return new THREE.Vector3(0, 1.62, 0.56);
      case 'arm.left': return new THREE.Vector3(-1.42, 0.65, 0);
      case 'arm.right': return new THREE.Vector3(1.42, 0.65, 0);
      case 'armor.ecu': return new THREE.Vector3(0, 0.45, -0.95);
      default: return new THREE.Vector3();
    }
  }

  _createPartMesh(part) {
    const g = new THREE.Group();
    let offset = new THREE.Vector3(0, 0, 1.2);

    switch (part.meshVariant) {
      case 'reactor-core': {
        g.position.set(0, 0.32, 0.88);
        offset = new THREE.Vector3(0, 0, 1.1);
        const core = new THREE.Mesh(
          new THREE.IcosahedronGeometry(0.26, 0),
          this.mats.accent
        );
        const cage = new THREE.Mesh(
          new THREE.IcosahedronGeometry(0.36, 0),
          this.mats.wire
        );
        g.add(core, cage);
        this.spinners.push({ obj: core, axis: 'y', speed: 0.9 });
        this.spinners.push({ obj: cage, axis: 'x', speed: -0.55 });
        break;
      }
      case 'twin-turbine': {
        g.position.set(0, 0.32, 0.98);
        offset = new THREE.Vector3(0, -0.3, 1.2);
        [-0.56, 0.56].forEach((x) => {
          const housing = new THREE.Mesh(
            new THREE.CylinderGeometry(0.22, 0.22, 0.24, 16),
            this.mats.chassisDark
          );
          housing.rotation.x = Math.PI / 2;
          housing.position.set(x, -0.18, -0.1);
          const rotor = new THREE.Mesh(
            createGearGeometry(0.12, 0.19, 8, 0.06),
            this.mats.accent
          );
          rotor.position.set(x, -0.18, 0.03);
          g.add(housing, rotor);
          this.spinners.push({ obj: rotor, axis: 'z', speed: x > 0 ? 2.6 : -2.6 });
        });
        break;
      }
      case 'telemetry-ring': {
        g.position.set(0, 0.32, 0.96);
        offset = new THREE.Vector3(0, 0.4, 0.9);
        const ring = new THREE.Mesh(
          new THREE.TorusGeometry(0.56, 0.022, 10, 32),
          this.mats.secondary
        );
        g.add(ring);
        this.spinners.push({ obj: ring, axis: 'z', speed: 0.4 });
        break;
      }
      case 'crystal-prism': {
        g.position.set(0, 2.22, 0);
        offset = new THREE.Vector3(0, 1.2, 0);
        const prism = new THREE.Mesh(
          new THREE.OctahedronGeometry(0.24, 0),
          this.mats.accent
        );
        prism.scale.set(0.8, 1.45, 0.8);
        const base = new THREE.Mesh(
          new THREE.CylinderGeometry(0.2, 0.28, 0.14, 6),
          this.mats.trim
        );
        base.position.y = -0.28;
        g.add(prism, base);
        this.spinners.push({ obj: prism, axis: 'y', speed: 1.1 });
        break;
      }
      case 'orbit-rings': {
        g.position.set(0, 1.72, 0);
        offset = new THREE.Vector3(0, 1.1, 0);
        const r1 = new THREE.Mesh(
          new THREE.TorusGeometry(0.76, 0.022, 10, 48),
          this.mats.trim
        );
        r1.rotation.x = Math.PI / 2.6;
        const r2 = new THREE.Mesh(
          new THREE.TorusGeometry(0.92, 0.018, 10, 48),
          this.mats.accent
        );
        r2.rotation.x = -Math.PI / 3.2;
        r2.rotation.y = Math.PI / 4;
        g.add(r1, r2);
        this.spinners.push({ obj: r1, axis: 'z', speed: 0.65 });
        this.spinners.push({ obj: r2, axis: 'y', speed: -0.5 });
        break;
      }
      case 'halo-crown': {
        g.position.set(0, 2.38, -0.05);
        offset = new THREE.Vector3(0, 1.3, -0.3);
        const crown = new THREE.Mesh(
          createGearGeometry(0.45, 0.56, 12, 0.05),
          this.mats.secondary
        );
        crown.rotation.x = Math.PI / 2;
        g.add(crown);
        this.spinners.push({ obj: crown, axis: 'z', speed: -0.75 });
        break;
      }
      case 'optic-lens': {
        g.position.set(0, 1.58, 0.56);
        offset = new THREE.Vector3(0, 0.2, 1.1);
        const visor = new THREE.Mesh(
          new THREE.BoxGeometry(0.68, 0.2, 0.18),
          this.mats.chassisDark
        );
        const frame = new THREE.Mesh(
          new THREE.TorusGeometry(0.14, 0.028, 10, 20),
          this.mats.trim
        );
        frame.position.z = 0.09;
        const pupil = new THREE.Mesh(
          new THREE.SphereGeometry(0.095, 16, 16),
          this.mats.accent
        );
        pupil.position.z = 0.08;
        g.add(visor, frame, pupil);
        break;
      }
      case 'acoustic-fins': {
        g.position.set(0, 1.58, 0.1);
        offset = new THREE.Vector3(0, 0.4, 0.8);
        [-0.64, 0.64].forEach((x) => {
          const fin = new THREE.Mesh(
            new THREE.BoxGeometry(0.08, 0.48, 0.28),
            this.mats.trim
          );
          fin.position.x = x;
          fin.rotation.z = x > 0 ? -0.25 : 0.25;
          const glow = new THREE.Mesh(
            new THREE.BoxGeometry(0.03, 0.36, 0.06),
            this.mats.accent
          );
          glow.position.set(x * 1.08, 0, 0.08);
          g.add(fin, glow);
        });
        break;
      }
      case 'scanner-bar': {
        g.position.set(0, 1.38, 0.58);
        offset = new THREE.Vector3(0, -0.2, 0.9);
        const bar = new THREE.Mesh(
          new THREE.BoxGeometry(0.56, 0.045, 0.06),
          this.mats.accent
        );
        g.add(bar);
        this.spinners.push({ obj: bar, axis: 'scanX', speed: 2.2 });
        break;
      }
      case 'precision-claw': {
        g.position.set(-1.55, 0.52, 0.12);
        offset = new THREE.Vector3(-1.3, 0, 0);
        const shoulder = new THREE.Mesh(
          new THREE.BoxGeometry(0.52, 0.44, 0.56),
          this.mats.chassis
        );
        const arm = new THREE.Mesh(
          new THREE.CylinderGeometry(0.12, 0.16, 0.95, 8),
          this.mats.trim
        );
        arm.position.set(-0.18, -0.58, 0.1);
        arm.rotation.z = -0.2;
        const nib = new THREE.Mesh(
          new THREE.ConeGeometry(0.14, 0.42, 6),
          this.mats.accent
        );
        nib.position.set(-0.28, -1.12, 0.12);
        nib.rotation.z = Math.PI - 0.2;
        g.add(shoulder, arm, nib);
        break;
      }
      case 'holo-projector': {
        g.position.set(-1.68, 0.98, 0.34);
        offset = new THREE.Vector3(-1.2, 0.5, 0.4);
        const pod = new THREE.Mesh(
          new THREE.CylinderGeometry(0.16, 0.22, 0.32, 6),
          this.mats.chassisDark
        );
        pod.rotation.x = Math.PI / 2;
        const cone = new THREE.Mesh(
          new THREE.ConeGeometry(0.32, 0.52, 12, 1, true),
          this.mats.glass
        );
        cone.rotation.x = -Math.PI / 2;
        cone.position.z = 0.42;
        g.add(pod, cone);
        break;
      }
      case 'balance-beam': {
        g.position.set(-1.42, 0.22, -0.25);
        offset = new THREE.Vector3(-1.1, -0.3, -0.4);
        const beam = new THREE.Mesh(
          new THREE.BoxGeometry(0.12, 0.88, 0.12),
          this.mats.trim
        );
        const plateA = new THREE.Mesh(
          new THREE.CylinderGeometry(0.18, 0.18, 0.04, 8),
          this.mats.secondary
        );
        plateA.position.set(-0.22, 0.34, 0);
        const plateB = plateA.clone();
        plateB.position.set(-0.22, -0.34, 0);
        g.add(beam, plateA, plateB);
        break;
      }
      case 'heavy-gauntlet': {
        g.position.set(1.55, 0.52, 0.12);
        offset = new THREE.Vector3(1.3, 0, 0);
        const pauldron = new THREE.Mesh(
          new THREE.BoxGeometry(0.58, 0.5, 0.64),
          this.mats.chassis
        );
        const piston = new THREE.Mesh(
          new THREE.CylinderGeometry(0.16, 0.19, 0.92, 8),
          this.mats.chassisDark
        );
        piston.position.set(0.2, -0.56, 0.1);
        piston.rotation.z = 0.2;
        const caliper = new THREE.Mesh(
          new THREE.TorusGeometry(0.22, 0.045, 8, 6, Math.PI * 1.4),
          this.mats.trim
        );
        caliper.position.set(0.3, -1.06, 0.14);
        const spark = new THREE.Mesh(
          new THREE.OctahedronGeometry(0.1, 0),
          this.mats.accent
        );
        spark.position.set(0.3, -1.06, 0.14);
        g.add(pauldron, piston, caliper, spark);
        this.spinners.push({ obj: spark, axis: 'y', speed: 1.8 });
        break;
      }
      case 'cinema-cannon': {
        g.position.set(1.74, 1.02, 0.28);
        offset = new THREE.Vector3(1.2, 0.5, 0.4);
        const barrel = new THREE.Mesh(
          new THREE.CylinderGeometry(0.18, 0.22, 0.72, 16),
          this.mats.chassisDark
        );
        barrel.rotation.x = Math.PI / 2;
        const lutRing = new THREE.Mesh(
          new THREE.TorusGeometry(0.23, 0.032, 10, 24),
          this.mats.secondary
        );
        lutRing.position.z = 0.28;
        g.add(barrel, lutRing);
        this.spinners.push({ obj: lutRing, axis: 'z', speed: 1.5 });
        break;
      }
      case 'servo-tendons': {
        g.position.set(1.42, 0.12, -0.28);
        offset = new THREE.Vector3(1.1, -0.3, -0.4);
        for (let i = 0; i < 3; i++) {
          const rod = new THREE.Mesh(
            new THREE.CylinderGeometry(0.035, 0.035, 0.85, 8),
            this.mats.accent
          );
          rod.position.set(0.12 * i, -0.2, -0.08 * i);
          rod.rotation.z = 0.25;
          g.add(rod);
        }
        break;
      }
      case 'hex-shield': {
        g.position.set(0, 0.42, -1.02);
        offset = new THREE.Vector3(0, 0, -1.3);
        const shield = new THREE.Mesh(
          new THREE.CylinderGeometry(0.82, 0.82, 0.06, 6),
          this.mats.glass
        );
        shield.rotation.x = Math.PI / 2;
        const border = new THREE.Mesh(
          new THREE.TorusGeometry(0.82, 0.03, 8, 6),
          this.mats.accent
        );
        g.add(shield, border);
        break;
      }
      case 'radar-wings': {
        g.position.set(0, 0.88, -0.96);
        offset = new THREE.Vector3(0, 0.6, -1.2);
        [-1, 1].forEach((s) => {
          const wing = new THREE.Mesh(
            new THREE.BoxGeometry(1.05, 0.34, 0.05),
            this.mats.glass
          );
          wing.position.set(s * 0.92, 0.25, -0.12);
          wing.rotation.y = s * -0.35;
          wing.rotation.z = s * 0.24;
          const spar = new THREE.Mesh(
            new THREE.BoxGeometry(1.1, 0.06, 0.08),
            this.mats.trim
          );
          spar.position.copy(wing.position);
          spar.rotation.copy(wing.rotation);
          g.add(wing, spar);
        });
        break;
      }
      case 'runic-array': {
        g.position.set(0, 0.45, -1.16);
        offset = new THREE.Vector3(0, 0.2, -1.4);
        const bigGear = new THREE.Mesh(
          createGearGeometry(0.92, 1.08, 18, 0.05),
          this.mats.trim
        );
        const innerRing = new THREE.Mesh(
          new THREE.TorusGeometry(0.62, 0.025, 10, 32),
          this.mats.secondary
        );
        g.add(bigGear, innerRing);
        this.spinners.push({ obj: bigGear, axis: 'z', speed: 0.35 });
        break;
      }
    }

    return { group: g, offset };
  }

  _buildSatellites() {
    // 3A Edge-Cloud collaboration satellites (手机终端 + AI Box 算力节点)
    this.satelliteGroup = new THREE.Group();
    this.scene.add(this.satelliteGroup);

    // Phone node
    this.phoneNode = new THREE.Group();
    const phoneBody = new THREE.Mesh(
      new THREE.BoxGeometry(0.32, 0.58, 0.06),
      this.mats.chassis
    );
    const phoneScreen = new THREE.Mesh(
      new THREE.BoxGeometry(0.26, 0.48, 0.07),
      this.mats.accent
    );
    this.phoneNode.add(phoneBody, phoneScreen);
    this.phoneNode.position.set(-3.1, 1.35, 1.35);
    this.satelliteGroup.add(this.phoneNode);

    // AI Box Server node
    this.boxNode = new THREE.Group();
    const boxBody = new THREE.Mesh(
      new THREE.BoxGeometry(0.56, 0.36, 0.56),
      this.mats.chassis
    );
    const boxStripe = new THREE.Mesh(
      new THREE.BoxGeometry(0.58, 0.06, 0.58),
      this.mats.secondary
    );
    this.boxNode.add(boxBody, boxStripe);
    this.boxNode.position.set(3.2, 1.25, -1.25);
    this.satelliteGroup.add(this.boxNode);

    // Energy link curves
    const makeLink = (end) => {
      const curve = new THREE.QuadraticBezierCurve3(
        new THREE.Vector3(0, 0.8, 0),
        new THREE.Vector3(end.x * 0.5, end.y + 0.55, end.z * 0.5),
        end.clone()
      );
      const pts = curve.getPoints(28);
      const geo = new THREE.BufferGeometry().setFromPoints(pts);
      const mat = new THREE.LineBasicMaterial({
        color: 0x2dd4bf,
        transparent: true,
        opacity: 0.42,
      });
      return new THREE.Line(geo, mat);
    };
    this.satLink1 = makeLink(this.phoneNode.position);
    this.satLink2 = makeLink(this.boxNode.position);
    this.satelliteGroup.add(this.satLink1, this.satLink2);
  }

  _spawnSnapPulse(socketId) {
    const anchor = this._socketAnchorPosition(socketId);
    const sGroup = this.socketGroups.get(socketId);
    const ring = new THREE.Mesh(
      new THREE.RingGeometry(0.12, 0.22, 24),
      new THREE.MeshBasicMaterial({
        color: this.mats.accent.color.clone(),
        transparent: true,
        opacity: 0.95,
        side: THREE.DoubleSide,
      })
    );
    ring.position.copy(anchor);
    ring.lookAt(this.camera.position);
    (sGroup || this.mechaRoot).add(ring);
    this.pulses.push({ mesh: ring, age: 0, maxAge: 0.55 });
  }

  setInstalledParts(installedSet, changedPartId = null) {
    this.installedIds = new Set(installedSet);
    for (const [id, entry] of this.partMeshes.entries()) {
      const next = this.installedIds.has(id) ? 1 : 0;
      entry.target = next;
    }
    if (changedPartId && this.installedIds.has(changedPartId)) {
      const entry = this.partMeshes.get(changedPartId);
      if (entry) this._spawnSnapPulse(entry.part.socket);
    }
  }

  setExplode(value) {
    this.explodeTarget = Math.max(0, Math.min(1, value));
  }

  setAutoOrbit(enabled) {
    this.autoOrbit = enabled;
  }

  setSatellites(enabled) {
    this.showSatellites = enabled;
    this.satelliteGroup.visible = enabled;
  }

  focusSocket(socketId) {
    this.selectedSocketId = socketId;
    if (!socketId) {
      this.resetCamera();
      return;
    }
    const socket = SOCKETS.find((s) => s.id === socketId);
    if (!socket) return;
    this.orbit.targetTheta = socket.camera.theta;
    this.orbit.targetPhi = socket.camera.phi;
    this.orbit.targetRadius = socket.camera.radius;
    this.orbit.targetLookAt.set(...socket.camera.target);
  }

  resetCamera() {
    this.selectedSocketId = null;
    this.orbit.targetTheta = 0.55;
    this.orbit.targetPhi = 1.18;
    this.orbit.targetRadius = 7.4;
    this.orbit.targetLookAt.set(0, 0.55, 0);
  }

  applySkin(skin) {
    const t = skin.three;
    this.scene.fog.color.set(t.fog);
    this.mats.chassis.color.setHex(t.chassis);
    this.mats.chassis.metalness = t.chassisMetalness;
    this.mats.chassis.roughness = t.chassisRoughness;

    this.mats.trim.color.setHex(t.trim);
    this.mats.trim.metalness = t.trimMetalness;
    this.mats.trim.roughness = t.trimRoughness;

    this.mats.accent.color.setHex(t.accent);
    this.mats.accent.emissive.setHex(t.accent);

    this.mats.secondary.color.setHex(t.secondary);
    this.mats.secondary.emissive.setHex(t.secondary);

    this.mats.glass.color.setHex(t.accent);
    this.mats.glass.emissive.setHex(t.accent);
    this.mats.wire.color.setHex(t.accent);
    this.mats.floor.color.setHex(t.floor);

    this.dialRing.material.color.setHex(t.accent);
    this.particleMat.color.setHex(t.accent);
    this.satLink1.material.color.setHex(t.accent);
    this.satLink2.material.color.setHex(t.secondary);

    this.keyLight.color.setHex(t.keyLight);
    this.rimLight.color.setHex(t.rimLight);
    this.fillLight.color.setHex(t.fillLight);
    this.coreLight.color.setHex(t.accent);

    for (const line of this.guideLines.values()) {
      line.material.color.setHex(t.accent);
    }

    // Update grid colors cleanly
    this.stageGroup.remove(this.gridHelper);
    this.gridHelper = new THREE.GridHelper(22, 28, t.gridMain, t.gridSub);
    this.gridHelper.position.y = -1.89;
    this.gridHelper.material.transparent = true;
    this.gridHelper.material.opacity = skin.mode === 'light' ? 0.32 : 0.24;
    this.stageGroup.add(this.gridHelper);

    this.container.style.background = `radial-gradient(circle at 50% 42%, ${t.bgTop} 0%, ${t.bgBottom} 100%)`;
  }

  _bindEvents() {
    const dom = this.renderer.domElement;

    dom.addEventListener('pointerdown', (e) => {
      this.orbit.dragging = true;
      this.orbit.moved = false;
      this.orbit.lastX = e.clientX;
      this.orbit.lastY = e.clientY;
      dom.setPointerCapture(e.pointerId);
    });

    dom.addEventListener('pointermove', (e) => {
      const rect = dom.getBoundingClientRect();
      this.pointer.x = ((e.clientX - rect.left) / rect.width) * 2 - 1;
      this.pointer.y = -((e.clientY - rect.top) / rect.height) * 2 + 1;

      if (this.orbit.dragging) {
        const dx = e.clientX - this.orbit.lastX;
        const dy = e.clientY - this.orbit.lastY;
        if (Math.abs(dx) + Math.abs(dy) > 3) this.orbit.moved = true;
        this.orbit.targetTheta -= dx * 0.008;
        this.orbit.targetPhi = Math.max(
          0.38,
          Math.min(Math.PI * 0.48, this.orbit.targetPhi - dy * 0.0065)
        );
        this.orbit.lastX = e.clientX;
        this.orbit.lastY = e.clientY;
        return;
      }

      // Hover raycast
      this.raycaster.setFromCamera(this.pointer, this.camera);
      const hits = this.raycaster.intersectObjects(this.pickables, false);
      const hitSocket = hits.find((h) => h.object.visible && h.object.parent?.visible)?.object
        ?.userData?.socketId || null;
      if (hitSocket !== this.hoveredSocketId) {
        this.hoveredSocketId = hitSocket;
        dom.style.cursor = hitSocket ? 'pointer' : 'grab';
        this.onHoverSocket?.(hitSocket);
      }
    });

    dom.addEventListener('pointerup', (e) => {
      this.orbit.dragging = false;
      if (!this.orbit.moved && this.hoveredSocketId) {
        this.onSelectSocket?.(this.hoveredSocketId);
      }
      try { dom.releasePointerCapture(e.pointerId); } catch {}
    });

    dom.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        this.orbit.targetRadius = Math.max(
          3.8,
          Math.min(11.5, this.orbit.targetRadius + e.deltaY * 0.0045)
        );
      },
      { passive: false }
    );

    this.resizeObserver = new ResizeObserver(() => this.resize());
    this.resizeObserver.observe(this.container);
  }

  resize() {
    const w = Math.max(this.container.clientWidth, 160);
    const h = Math.max(this.container.clientHeight, 140);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(w, h, false);
  }

  _animate() {
    requestAnimationFrame(() => this._animate());
    const dt = Math.min(this.clock.getDelta(), 0.05);
    const elapsed = this.clock.elapsedTime;

    // Gentle hover levitation for the Mohist mecha
    this.mechaRoot.position.y = Math.sin(elapsed * 1.4) * 0.055;

    // Auto orbit when active & not dragging
    if (this.autoOrbit && !this.orbit.dragging) {
      this.orbit.targetTheta += dt * 0.32;
    }

    // Smooth camera damping
    const damp = 1 - Math.exp(-7.5 * dt);
    this.orbit.theta += (this.orbit.targetTheta - this.orbit.theta) * damp;
    this.orbit.phi += (this.orbit.targetPhi - this.orbit.phi) * damp;
    this.orbit.radius += (this.orbit.targetRadius - this.orbit.radius) * damp;
    this.orbit.lookAt.lerp(this.orbit.targetLookAt, damp);

    const sinPhi = Math.sin(this.orbit.phi);
    this.camera.position.set(
      this.orbit.lookAt.x + this.orbit.radius * sinPhi * Math.sin(this.orbit.theta),
      this.orbit.lookAt.y + this.orbit.radius * Math.cos(this.orbit.phi),
      this.orbit.lookAt.z + this.orbit.radius * sinPhi * Math.cos(this.orbit.theta)
    );
    this.camera.lookAt(this.orbit.lookAt);

    // Exploded view interpolation
    this.explodeCurrent += (this.explodeTarget - this.explodeCurrent) * (1 - Math.exp(-8 * dt));
    for (const [id, sGroup] of this.socketGroups.entries()) {
      const dir = sGroup.userData.explodeDir;
      sGroup.position.copy(dir).multiplyScalar(this.explodeCurrent);
      const line = this.guideLines.get(id);
      if (line) {
        line.material.opacity = this.explodeCurrent * 0.65;
        line.visible = this.explodeCurrent > 0.02;
      }
    }

    // Part snap-in / detach animation
    for (const entry of this.partMeshes.values()) {
      entry.anim += (entry.target - entry.anim) * (1 - Math.exp(-10 * dt));
      const v = entry.anim;
      entry.group.visible = v > 0.02;
      if (entry.group.visible) {
        const easeOut = 1 - Math.pow(1 - v, 3);
        entry.group.position
          .copy(entry.basePos)
          .addScaledVector(entry.slideOffset, 1 - easeOut);
        const s = 0.25 + 0.75 * easeOut;
        entry.group.scale.setScalar(s);
      }
    }

    // Mechanical spinners & scanners
    for (const sp of this.spinners) {
      if (sp.axis === 'scanX') {
        sp.obj.position.x = Math.sin(elapsed * sp.speed) * 0.16;
      } else {
        sp.obj.rotation[sp.axis] += dt * sp.speed;
      }
    }

    // Core pulse glow
    this.coreLight.intensity = 2.8 + Math.sin(elapsed * 3.1) * 0.6;
    this.particles.rotation.y = elapsed * 0.04;

    // 3A Satellites gentle bobbing
    if (this.satelliteGroup.visible) {
      this.phoneNode.position.y = 1.35 + Math.sin(elapsed * 1.8) * 0.12;
      this.phoneNode.rotation.y = elapsed * 0.45;
      this.boxNode.position.y = 1.25 + Math.cos(elapsed * 1.5) * 0.1;
      this.boxNode.rotation.y = -elapsed * 0.35;
    }

    // Snap-in pulse rings
    for (let i = this.pulses.length - 1; i >= 0; i--) {
      const p = this.pulses[i];
      p.age += dt;
      const t = p.age / p.maxAge;
      if (t >= 1) {
        p.mesh.parent?.remove(p.mesh);
        p.mesh.geometry.dispose();
        p.mesh.material.dispose();
        this.pulses.splice(i, 1);
      } else {
        p.mesh.scale.setScalar(1 + t * 4.2);
        p.mesh.material.opacity = (1 - t) * 0.9;
        p.mesh.lookAt(this.camera.position);
      }
    }

    this.renderer.render(this.scene, this.camera);
  }
}
